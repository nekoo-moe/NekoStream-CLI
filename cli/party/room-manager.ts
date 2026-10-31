/**
 * Watch Party — Room Manager
 *
 * Manages the in-memory lifecycle of Watch Party rooms:
 * create, join, leave, kick, sync, heartbeat, dissolve.
 *
 * Rooms are ephemeral — they only live in-process. When the host
 * disconnects the room is dissolved and all guests are notified.
 */

import type { WebSocket } from 'ws';
import type {
  PartyRoom,
  PartyMember,
  PlaybackState,
  RoomPublicInfo,
  RoomSettings,
  SignalingMessage,
} from './types.js';

const ROOM_ID_CHARS = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
const MAX_MEMBERS = parseInt(process.env['NEKO_PARTY_MAX_MEMBERS'] ?? '8', 10);
const HEARTBEAT_INTERVAL_MS = 5_000;

// ── Internal state ────────────────────────────────────────────────────────────

const rooms = new Map<string, PartyRoom>();
/** Map from peerId → WebSocket for all connected party participants */
const peerSockets = new Map<string, WebSocket>();

// ── Helpers ───────────────────────────────────────────────────────────────────

function generateRoomId(): string {
  let id: string;
  do {
    id =
      'NEKO-' +
      Array.from({ length: 6 }, () =>
        ROOM_ID_CHARS[Math.floor(Math.random() * ROOM_ID_CHARS.length)]
      ).join('');
  } while (rooms.has(id));
  return id;
}

function send(ws: WebSocket, msg: SignalingMessage): void {
  if (ws.readyState === ws.OPEN) {
    ws.send(JSON.stringify(msg));
  }
}

function roomToPublic(room: PartyRoom): RoomPublicInfo {
  return {
    id: room.id,
    hostPeerId: room.hostPeerId,
    members: Array.from(room.members.values()),
    playback: room.playback,
    settings: room.settings,
    tunnelUrl: room.tunnelUrl ?? null,
    homeFeed: room.homeFeed,
  };
}

// ── Public API ────────────────────────────────────────────────────────────────

export function registerPeerSocket(peerId: string, ws: WebSocket): void {
  peerSockets.set(peerId, ws);
}

export function unregisterPeerSocket(peerId: string): void {
  peerSockets.delete(peerId);
}

export function createRoom(hostPeerId: string, nickname: string): PartyRoom {
  const id = generateRoomId();
  let cleanName = (nickname || 'Host').trim();
  if (cleanName.length < 2) cleanName = 'Host';
  if (cleanName.length > 20) cleanName = cleanName.slice(0, 20);

  const host: PartyMember = {
    peerId: hostPeerId,
    nickname: cleanName,
    isHost: true,
    micMuted: false,
    deafened: false,
    speaking: false,
    connectedAt: Date.now(),
  };
  const room: PartyRoom = {
    id,
    hostPeerId,
    members: new Map([[hostPeerId, host]]),
    playback: {
      animeId: '',
      episodeId: '',
      time: 0,
      playing: false,
      rate: 1,
      updatedAt: Date.now(),
    },
    settings: {
      allowPeerControl: false,
      locked: false,
    },
    createdAt: Date.now(),
  };
  rooms.set(id, room);
  return room;
}

export function joinRoom(
  roomId: string,
  peerId: string,
  nickname: string
): { ok: true; member: PartyMember; room: RoomPublicInfo } | { ok: false; reason: string } {
  const room = rooms.get(roomId);
  if (!room) return { ok: false, reason: 'Phòng không tồn tại hoặc đã kết thúc.' };
  if (room.settings.locked) return { ok: false, reason: 'Phòng đã bị khóa.' };
  if (!room.members.has(peerId) && room.members.size >= MAX_MEMBERS)
    return { ok: false, reason: `Phòng đã đầy (tối đa ${MAX_MEMBERS} người).` };

  const isHost = peerId === room.hostPeerId || room.members.get(peerId)?.isHost === true;
  const existing = room.members.get(peerId);

  // Clean and sanitize nickname
  let cleanName = (nickname || existing?.nickname || (isHost ? 'Host' : 'Thành viên')).trim();
  if (cleanName.length < 2) cleanName = isHost ? 'Host' : 'Thành viên';
  if (cleanName.length > 20) cleanName = cleanName.slice(0, 20);

  // Check for duplicate nicknames among other members in the room
  let uniqueName = cleanName;
  let counter = 1;
  const otherNames = new Set(
    Array.from(room.members.values())
      .filter((m) => m.peerId !== peerId)
      .map((m) => m.nickname.toLowerCase().trim())
  );

  while (otherNames.has(uniqueName.toLowerCase().trim())) {
    uniqueName = `${cleanName} (${counter})`;
    counter++;
  }

  const member: PartyMember = {
    peerId,
    nickname: uniqueName,
    isHost,
    micMuted: existing?.micMuted ?? false,
    deafened: existing?.deafened ?? false,
    speaking: existing?.speaking ?? false,
    connectedAt: existing?.connectedAt ?? Date.now(),
  };
  room.members.set(peerId, member);

  // Notify other members
  broadcastToRoom(room, { type: 'room_member_joined', member }, peerId);

  return { ok: true, member, room: roomToPublic(room) };
}

export function leaveRoom(roomId: string, peerId: string): void {
  const room = rooms.get(roomId);
  if (!room) return;

  const member = room.members.get(peerId);
  if (!member) return;

  room.members.delete(peerId);
  peerSockets.delete(peerId);

  if (peerId === room.hostPeerId) {
    // Host left → dissolve
    dissolveRoom(roomId, 'Host đã thoát phòng.');
  } else {
    broadcastToRoom(room, { type: 'party_member_left', peerId, nickname: member.nickname });
  }
}

export function kickMember(
  roomId: string,
  hostPeerId: string,
  targetPeerId: string
): { ok: boolean; reason?: string } {
  const room = rooms.get(roomId);
  if (!room) return { ok: false, reason: 'Phòng không tồn tại.' };
  if (room.hostPeerId !== hostPeerId) return { ok: false, reason: 'Chỉ Host mới có quyền kick.' };
  if (!room.members.has(targetPeerId)) return { ok: false, reason: 'Thành viên không tồn tại.' };

  const targetWs = peerSockets.get(targetPeerId);
  if (targetWs) {
    send(targetWs, { type: 'party_kicked', reason: 'Bạn đã bị Host đá khỏi phòng.' });
    targetWs.close(1000, 'kicked');
  }
  room.members.delete(targetPeerId);
  peerSockets.delete(targetPeerId);

  const kicked = room.members.get(targetPeerId);
  broadcastToRoom(room, {
    type: 'party_member_left',
    peerId: targetPeerId,
    nickname: kicked?.nickname ?? targetPeerId,
  });
  return { ok: true };
}

export function updatePlayback(
  roomId: string,
  peerId: string,
  action: 'play' | 'pause' | 'seek' | 'episode',
  data: Partial<PlaybackState>
): { ok: boolean; reason?: string } {
  const room = rooms.get(roomId);
  if (!room) return { ok: false, reason: 'Phòng không tồn tại.' };

  const member = room.members.get(peerId);
  if (!member) return { ok: false, reason: 'Không phải thành viên phòng.' };
  if (!room.settings.allowPeerControl && peerId !== room.hostPeerId) {
    return { ok: false, reason: 'Chỉ Host mới có quyền điều khiển phát.' };
  }

  Object.assign(room.playback, data, { updatedAt: Date.now() });

  broadcastToRoom(
    room,
    {
      type: 'sync_action',
      action,
      time: room.playback.time,
      timestamp: Date.now(),
      animeId: room.playback.animeId,
      episodeId: room.playback.episodeId,
    },
    peerId // exclude sender
  );
  return { ok: true };
}

export function updateRoomSettings(
  roomId: string,
  hostPeerId: string,
  patch: Partial<RoomSettings>
): { ok: boolean; reason?: string } {
  const room = rooms.get(roomId);
  if (!room) return { ok: false, reason: 'Phòng không tồn tại.' };
  if (room.hostPeerId !== hostPeerId) return { ok: false, reason: 'Chỉ Host mới có quyền.' };

  Object.assign(room.settings, patch);
  broadcastToRoom(room, { type: 'room_settings_broadcast', settings: room.settings });
  return { ok: true };
}

export function relayVoiceSignal(
  roomId: string,
  fromPeerId: string,
  targetPeerId: string,
  kind: 'offer' | 'answer' | 'ice',
  payload: unknown
): void {
  const targetWs = peerSockets.get(targetPeerId);
  if (targetWs) {
    send(targetWs, { type: 'voice_relay', fromPeerId, kind, payload });
  }
}

export function setSpeaking(roomId: string, peerId: string, speaking: boolean): void {
  const room = rooms.get(roomId);
  if (!room) return;
  const member = room.members.get(peerId);
  if (member) member.speaking = speaking;
  broadcastToRoom(room, { type: 'voice_speaking_broadcast', peerId, speaking });
}

export function getRoom(roomId: string): PartyRoom | undefined {
  return rooms.get(roomId);
}

export function getRoomPublicInfo(roomId: string): RoomPublicInfo | undefined {
  const room = rooms.get(roomId);
  return room ? roomToPublic(room) : undefined;
}

export function broadcastToRoom(
  room: PartyRoom,
  msg: SignalingMessage,
  excludePeerId?: string
): void {
  for (const peerId of room.members.keys()) {
    if (peerId === excludePeerId) continue;
    const ws = peerSockets.get(peerId);
    if (ws) send(ws, msg);
  }
}

function dissolveRoom(roomId: string, reason: string): void {
  const room = rooms.get(roomId);
  if (!room) return;
  broadcastToRoom(room, { type: 'room_dissolved', reason });
  // Close all websockets for this room
  for (const peerId of room.members.keys()) {
    const ws = peerSockets.get(peerId);
    ws?.close(1000, 'room_dissolved');
    peerSockets.delete(peerId);
  }
  rooms.delete(roomId);
}

export function setRoomTunnelUrl(roomId: string, tunnelUrl: string | null): void {
  const room = rooms.get(roomId);
  if (room) {
    room.tunnelUrl = tunnelUrl;
  }
}

export function setAllRoomsTunnelUrl(tunnelUrl: string | null): void {
  for (const room of rooms.values()) {
    room.tunnelUrl = tunnelUrl;
  }
}

// ── Heartbeat ─────────────────────────────────────────────────────────────────

const heartbeatInterval = setInterval(() => {
  for (const room of rooms.values()) {
    broadcastToRoom(room, {
      type: 'sync_heartbeat',
      time: room.playback.time,
      playing: room.playback.playing,
      rate: room.playback.rate,
      timestamp: Date.now(),
    });
  }
}, HEARTBEAT_INTERVAL_MS);

// Allow Node to exit cleanly without waiting on heartbeat timer
heartbeatInterval.unref();
