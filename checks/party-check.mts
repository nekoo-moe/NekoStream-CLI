import assert from 'node:assert/strict'
import * as roomManager from '../cli/party/room-manager.js'

async function runPartyChecks() {
  console.log('--- Watch Party Room Manager Checks ---')

  // 1. Create Room
  const hostPeerId = 'peer-host-1'
  const room = roomManager.createRoom(hostPeerId, 'NekoHost')
  assert.ok(room.id.startsWith('NEKO-'), 'Room ID should start with NEKO-')
  assert.equal(room.id.length, 11, 'Room ID should be 11 characters (NEKO-XXXXXX)')
  assert.equal(room.hostPeerId, hostPeerId, 'Host ID matches')
  assert.equal(room.members.size, 1, 'Room initially has 1 member (host)')
  console.log('  ok  room creation and ID format validation')

  // 2. Join Room
  const guestPeerId = 'peer-guest-2'
  const joinResult = roomManager.joinRoom(room.id, guestPeerId, 'NekoGuest')
  assert.ok(joinResult.ok, 'Guest join succeeds')
  assert.equal(room.members.size, 2, 'Room now has 2 members')
  assert.equal(joinResult.member.nickname, 'NekoGuest', 'Guest nickname matches')
  assert.equal(joinResult.member.isHost, false, 'Guest is not host')

  // 2b. Duplicate Nickname Check
  const duplicateGuestId = 'peer-guest-3'
  const duplicateResult = roomManager.joinRoom(room.id, duplicateGuestId, 'NekoGuest')
  assert.ok(duplicateResult.ok, 'Duplicate guest join succeeds')
  assert.equal(duplicateResult.member.nickname, 'NekoGuest (1)', 'Duplicate nickname automatically suffixed with (1)')
  assert.equal(room.members.size, 3, 'Room now has 3 members')
  roomManager.leaveRoom(room.id, duplicateGuestId)
  console.log('  ok  guest join room & duplicate nickname validation')

  // 3. Playback control permissions (default: peer control is disabled)
  const nonHostSeek = roomManager.updatePlayback(room.id, guestPeerId, 'seek', { time: 100 })
  assert.equal(nonHostSeek.ok, false, 'Non-host cannot seek when peer control is disabled')

  const hostSeek = roomManager.updatePlayback(room.id, hostPeerId, 'seek', { time: 120 })
  assert.equal(hostSeek.ok, true, 'Host can seek anytime')
  assert.equal(room.playback.time, 120, 'Playback time updated to 120')

  // Enable peer control
  roomManager.updateRoomSettings(room.id, hostPeerId, { allowPeerControl: true })
  const guestSeekAllowed = roomManager.updatePlayback(room.id, guestPeerId, 'seek', { time: 150 })
  assert.equal(guestSeekAllowed.ok, true, 'Guest can seek when allowPeerControl is true')
  assert.equal(room.playback.time, 150, 'Playback time updated by guest')
  console.log('  ok  playback permission gating and host control override')

  // 4. Kick member
  const kickResult = roomManager.kickMember(room.id, hostPeerId, guestPeerId)
  assert.ok(kickResult.ok, 'Host can kick member')
  assert.equal(room.members.has(guestPeerId), false, 'Kicked guest removed from room')
  console.log('  ok  host kick member validation')

  // 5. Dissolve on Host leave
  roomManager.leaveRoom(room.id, hostPeerId)
  assert.equal(roomManager.getRoom(room.id), undefined, 'Room dissolved when host leaves')
  console.log('  ok  room dissolved on host leave')

  console.log('\nparty-check: all checks passed\n')
}

void runPartyChecks()

