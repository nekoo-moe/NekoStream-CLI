<template>
  <!-- Watch Party Room & Lobby Dialog -->
  <Teleport to="body">
    <Transition name="party-dialog">
      <div
        v-if="modelValue"
        class="fixed inset-0 z-[200] flex items-center justify-center p-3 sm:p-6"
        @click.self="$emit('update:modelValue', false)"
      >
        <!-- Scrim -->
        <div class="absolute inset-0 bg-black/75 backdrop-blur-md" />

        <!-- Dialog surface (Horizontal rectangle layout) -->
        <div
          class="relative w-full max-h-[92vh] bg-md-surface-container-high rounded-[28px] shadow-2xl flex flex-col border border-md-outline-variant/40 overflow-hidden transition-all duration-300"
          :class="isInParty ? 'max-w-4xl' : 'max-w-lg'"
          role="dialog"
          aria-modal="true"
          aria-label="Sảnh xem chung Watch Party"
        >
          <!-- Header -->
          <div class="flex items-center justify-between px-6 py-4 border-b border-md-outline-variant/40 bg-md-surface-container shrink-0">
            <div class="flex items-center gap-3">
              <div class="w-10 h-10 rounded-full bg-md-primary/15 text-md-primary flex items-center justify-center">
                <span class="material-symbols-rounded text-2xl">groups</span>
              </div>
              <div>
                <h2 class="text-title-large text-md-on-surface font-bold">
                  {{ isInParty ? 'Sảnh xem chung (Watch Party)' : (inviteRoomId ? 'Tham gia phòng xem chung' : 'Sảnh xem chung') }}
                </h2>
                <p class="text-body-small text-md-on-surface-variant">
                  {{ isInParty ? `Phòng ${currentRoom?.id} • ${members.length} người đang tham gia` : 'Xem anime cùng bạn bè với thoại trực tiếp và đồng bộ 100%' }}
                </p>
              </div>
            </div>
            <button
              type="button"
              class="w-10 h-10 rounded-full hover:bg-md-on-surface/10 text-md-on-surface-variant flex items-center justify-center transition-colors"
              title="Đóng"
              @click="$emit('update:modelValue', false)"
            >
              <span class="material-symbols-rounded">close</span>
            </button>
          </div>

          <!-- Body Content -->
          <div class="p-5 sm:p-6 overflow-y-auto touch-scroll flex-1">
            <!-- ───────────────────────────────────────────────────────────── -->
            <!-- CASE 1: NOT IN PARTY (Create or Join Mode)                   -->
            <!-- ───────────────────────────────────────────────────────────── -->
            <div v-if="!isInParty" class="space-y-5 py-2">
              <!-- Invited mode (from ?party= URL) -->
              <div v-if="inviteRoomId" class="bg-md-primary-container/30 border border-md-primary/40 rounded-2xl p-4 text-center space-y-1">
                <p class="text-label-medium text-md-primary font-semibold">Lời mời tham gia phòng xem chung</p>
                <p class="text-headline-small font-black font-mono text-md-on-surface">{{ inviteRoomId }}</p>
                <p class="text-body-small text-md-on-surface-variant">Nhập tên của bạn bên dưới để vào sảnh xem chung ngay.</p>
              </div>

              <!-- Tabs: Create vs Join (if not invited by direct link) -->
              <div v-else class="flex border-b border-md-outline-variant/40 mb-2">
                <button
                  type="button"
                  class="flex-1 pb-3 text-center text-label-large font-bold transition-colors relative"
                  :class="activeEntryTab === 'create' ? 'text-md-primary' : 'text-md-on-surface-variant hover:text-md-on-surface'"
                  @click="activeEntryTab = 'create'"
                >
                  Tạo phòng mới
                  <span v-if="activeEntryTab === 'create'" class="absolute bottom-0 left-0 right-0 h-0.5 bg-md-primary rounded-t" />
                </button>
                <button
                  type="button"
                  class="flex-1 pb-3 text-center text-label-large font-bold transition-colors relative"
                  :class="activeEntryTab === 'join' ? 'text-md-primary' : 'text-md-on-surface-variant hover:text-md-on-surface'"
                  @click="activeEntryTab = 'join'"
                >
                  Vào bằng mã phòng
                  <span v-if="activeEntryTab === 'join'" class="absolute bottom-0 left-0 right-0 h-0.5 bg-md-primary rounded-t" />
                </button>
              </div>

              <!-- Room Code Input (if in Join Tab and not invited) -->
              <div v-if="activeEntryTab === 'join' && !inviteRoomId">
                <label class="text-label-medium text-md-on-surface-variant mb-1.5 block font-medium">Mã phòng 6 chữ số</label>
                <input
                  v-model="joinRoomCode"
                  type="text"
                  maxlength="11"
                  placeholder="Ví dụ: NEKO-87UBKT"
                  class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-large font-mono font-bold text-md-on-surface outline-none border border-md-outline-variant focus:border-md-primary uppercase transition-colors"
                />
              </div>

              <!-- Nickname input -->
              <div>
                <label class="text-label-medium text-md-on-surface-variant mb-1.5 block font-medium">Tên hiển thị của bạn</label>
                <input
                  v-model="nickname"
                  type="text"
                  maxlength="20"
                  placeholder="Nhập tên (ví dụ: Neko, heiznerd...)"
                  class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-large text-md-on-surface outline-none border border-md-outline-variant focus:border-md-primary transition-colors"
                  @keydown.enter="handleEntrySubmit"
                />
              </div>

              <!-- Submit button -->
              <button
                type="button"
                :disabled="!nickname.trim() || isSubmitting || (activeEntryTab === 'join' && !targetRoomId)"
                class="w-full flex items-center justify-center gap-2 bg-md-primary text-md-on-primary rounded-full py-3.5 font-bold text-label-large disabled:opacity-40 hover:bg-md-primary/90 active:scale-[.98] transition-all shadow-lg shadow-md-primary/20"
                @click="handleEntrySubmit"
              >
                <span class="material-symbols-rounded text-xl">{{ isHostMode ? 'add' : 'login' }}</span>
                {{ isSubmitting ? 'Đang kết nối...' : (isHostMode ? 'Tạo phòng xem chung' : 'Vào sảnh xem chung') }}
              </button>
            </div>

            <!-- ───────────────────────────────────────────────────────────── -->
            <!-- CASE 2: IN PARTY (Lobby Room Dashboard - 2 Columns)          -->
            <!-- ───────────────────────────────────────────────────────────── -->
            <div v-else class="space-y-5">
              <!-- Top Banner: Room Code & Action Buttons -->
              <div class="flex flex-col sm:flex-row items-center justify-between gap-3 bg-md-surface-container rounded-2xl p-4 border border-md-outline-variant/40">
                <div class="flex items-center gap-3">
                  <span class="text-label-large text-md-on-surface-variant font-medium">Mã phòng:</span>
                  <span class="text-headline-small font-black font-mono text-md-primary tracking-wider">
                    {{ currentRoom?.id }}
                  </span>
                  <span
                    class="px-2 py-0.5 rounded-full text-[10px] font-bold uppercase tracking-wider"
                    :class="isHost ? 'bg-md-primary/20 text-md-primary' : 'bg-md-secondary-container text-md-on-secondary-container'"
                  >
                    {{ isHost ? 'Chủ phòng' : 'Khách' }}
                  </span>
                </div>

                <div class="flex items-center gap-2 w-full sm:w-auto">
                  <button
                    type="button"
                    class="flex-1 sm:flex-none flex items-center justify-center gap-1.5 px-4 py-2 rounded-full font-medium text-label-medium transition-all"
                    :class="copied === 'code' ? 'bg-md-tertiary-container text-md-on-tertiary-container' : 'bg-md-surface-container-highest text-md-primary hover:bg-md-primary/10'"
                    @click="copyText(currentRoom!.id, 'code')"
                  >
                    <span class="material-symbols-rounded text-base">
                      {{ copied === 'code' ? 'check' : 'content_copy' }}
                    </span>
                    {{ copied === 'code' ? 'Đã sao chép mã!' : 'Sao chép mã' }}
                  </button>

                  <button
                    type="button"
                    class="flex-1 sm:flex-none flex items-center justify-center gap-1.5 px-4 py-2 rounded-full font-medium text-label-medium transition-all"
                    :class="copied === 'primary_link' ? 'bg-md-tertiary-container text-md-on-tertiary-container' : 'bg-md-primary text-md-on-primary hover:bg-md-primary/90'"
                    @click="copyText(primaryShareLink, 'primary_link')"
                  >
                    <span class="material-symbols-rounded text-base">
                      {{ copied === 'primary_link' ? 'check' : 'link' }}
                    </span>
                    {{ copied === 'primary_link' ? 'Đã sao chép link!' : 'Sao chép link mời' }}
                  </button>
                </div>
              </div>

              <!-- Two Equal Columns -->
              <div class="grid grid-cols-1 md:grid-cols-2 gap-5">
                <!-- Column 1: Members List & Voice / Chat -->
                <div class="bg-md-surface-container rounded-3xl p-5 border border-md-outline-variant/40 flex flex-col justify-between space-y-4">
                  <div>
                    <div class="flex items-center justify-between mb-2">
                      <div class="flex items-center gap-2">
                        <span class="material-symbols-rounded text-md-primary">group</span>
                        <h3 class="text-title-medium font-bold text-md-on-surface">Thành viên trong phòng</h3>
                      </div>
                      <span class="px-2 py-0.5 rounded-full text-label-small font-bold bg-md-primary/15 text-md-primary">
                        {{ members.length }} người
                      </span>
                    </div>

                    <!-- Members List -->
                    <div class="space-y-2 max-h-56 overflow-y-auto touch-scroll pr-1">
                      <div
                        v-for="m in members"
                        :key="m.peerId"
                        class="flex items-center justify-between p-2.5 rounded-2xl bg-md-surface-container-highest/60 border border-md-outline-variant/20"
                      >
                        <div class="flex items-center gap-2.5 min-w-0">
                          <div
                            class="w-9 h-9 rounded-full flex items-center justify-center font-bold text-xs shrink-0"
                            :class="[
                              m.isHost ? 'bg-md-primary text-md-on-primary' : 'bg-md-secondary-container text-md-on-secondary-container',
                              m.speaking ? 'ring-2 ring-md-tertiary ring-offset-2 ring-offset-md-surface-container animate-pulse' : ''
                            ]"
                          >
                            {{ m.nickname.charAt(0).toUpperCase() }}
                          </div>
                          <div class="min-w-0">
                            <div class="flex items-center gap-1.5">
                              <span class="text-body-medium font-semibold text-md-on-surface truncate">{{ m.nickname }}</span>
                              <span v-if="m.isHost" class="px-1.5 py-0.2 rounded text-[9px] font-bold bg-md-primary/20 text-md-primary shrink-0">HOST</span>
                              <span v-if="m.peerId === partyState.selfMember?.peerId" class="px-1.5 py-0.2 rounded text-[9px] font-bold bg-md-surface-container-highest text-md-on-surface-variant shrink-0">BẠN</span>
                            </div>
                            <p class="text-[11px] text-md-on-surface-variant">
                              {{ (m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'Đang nói...' : (m.micMuted ? 'Đã tắt mic' : 'Đang nghe') }}
                            </p>
                          </div>
                        </div>

                        <div class="flex items-center gap-1 shrink-0">
                          <span
                            class="material-symbols-rounded text-base"
                            :class="m.micMuted ? 'text-md-error' : ((m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'text-md-tertiary animate-pulse' : 'text-md-on-surface-variant')"
                          >
                            {{ m.micMuted ? 'mic_off' : 'mic' }}
                          </span>
                          <button
                            v-if="isHost && !m.isHost"
                            type="button"
                            class="w-7 h-7 flex items-center justify-center rounded-full text-md-error hover:bg-md-error/10 active:scale-90 transition-all ml-1"
                            title="Đá khỏi phòng"
                            @click="kickMember(m.peerId)"
                          >
                            <span class="material-symbols-rounded text-sm">person_remove</span>
                          </button>
                        </div>
                      </div>
                    </div>
                  </div>

                  <!-- Voice & Chat Toolbar inside Lobby -->
                  <div class="bg-md-surface-container-highest/80 rounded-2xl p-3 border border-md-outline-variant/30 space-y-3">
                    <div class="flex items-center justify-between">
                      <div class="flex items-center gap-2">
                        <span
                          class="w-2.5 h-2.5 rounded-full"
                          :class="partyState.isVoiceConnected ? 'bg-md-tertiary animate-pulse' : 'bg-md-on-surface-variant/40'"
                        />
                        <span class="text-label-medium font-semibold text-md-on-surface">Đàm thoại Voice Chat</span>
                      </div>

                      <!-- Not yet joined voice -->
                      <button
                        v-if="!partyState.isVoiceConnected"
                        type="button"
                        class="px-3 py-1.5 rounded-full flex items-center gap-1.5 text-xs font-bold bg-md-primary text-md-on-primary hover:bg-md-primary/90 active:scale-95 transition-all shadow-md shadow-md-primary/20"
                        @click="joinVoiceChat"
                      >
                        <span class="material-symbols-rounded text-base">mic</span>
                        Vào Voice Chat
                      </button>

                      <!-- Already joined voice -->
                      <div v-else class="flex items-center gap-1.5">
                        <button
                          type="button"
                          class="px-3 py-1.5 rounded-full flex items-center gap-1 text-xs font-semibold transition-all"
                          :class="isLocalMuted ? 'bg-md-error/20 text-md-error' : 'bg-md-primary/20 text-md-primary'"
                          @click="toggleLocalMic"
                        >
                          <span class="material-symbols-rounded text-base">{{ isLocalMuted ? 'mic_off' : 'mic' }}</span>
                          {{ isLocalMuted ? 'Bật Mic' : 'Đang bật mic' }}
                        </button>
                        <button
                          type="button"
                          class="p-1.5 rounded-full text-md-on-surface-variant hover:bg-md-on-surface/10 transition-colors"
                          :class="isLocalDeafened ? 'text-md-error' : ''"
                          :title="isLocalDeafened ? 'Bật tiếng phòng' : 'Tắt tiếng phòng'"
                          @click="toggleLocalDeafen"
                        >
                          <span class="material-symbols-rounded text-base">{{ isLocalDeafened ? 'volume_off' : 'volume_up' }}</span>
                        </button>
                      </div>
                    </div>

                    <!-- Mini Lobby Chat Stream -->
                    <div v-if="partyState.chatMessages.length > 0" class="max-h-24 overflow-y-auto space-y-1.5 pr-1 touch-scroll text-xs">
                      <div
                        v-for="(msg, idx) in partyState.chatMessages.slice(-8)"
                        :key="idx"
                        class="flex items-start gap-1.5 bg-md-surface-container/60 px-2.5 py-1 rounded-xl"
                      >
                        <span class="font-bold text-md-primary shrink-0">{{ msg.nickname }}:</span>
                        <span class="text-md-on-surface break-words">{{ msg.text }}</span>
                      </div>
                    </div>

                    <!-- Mini Lobby Chat Input -->
                    <form class="flex items-center gap-2 pt-1" @submit.prevent="sendLobbyMessage">
                      <input
                        v-model="lobbyInputMsg"
                        type="text"
                        maxlength="150"
                        placeholder="Nhắn tin cho cả phòng..."
                        class="flex-1 bg-md-surface-container rounded-full px-3.5 py-1.5 text-xs text-md-on-surface outline-none border border-transparent focus:border-md-primary"
                      />
                      <button
                        type="submit"
                        :disabled="!lobbyInputMsg.trim()"
                        class="w-8 h-8 flex items-center justify-center rounded-full bg-md-primary text-md-on-primary disabled:opacity-40"
                      >
                        <span class="material-symbols-rounded text-sm">send</span>
                      </button>
                    </form>
                  </div>
                </div>

                <!-- Column 2: Movie Sync Status & Invite Links -->
                <div class="bg-md-surface-container rounded-3xl p-5 border border-md-outline-variant/40 flex flex-col justify-between space-y-4">
                  <!-- Movie Sync Status Box -->
                  <div class="bg-md-surface-container-highest/60 rounded-2xl p-4 border border-md-outline-variant/30 space-y-2">
                    <div class="flex items-center gap-2">
                      <span class="material-symbols-rounded text-md-primary">movie</span>
                      <h4 class="text-label-large font-bold text-md-on-surface">Trạng thái phát phim</h4>
                    </div>

                    <div v-if="hasActivePlayback" class="space-y-2">
                      <p class="text-body-small text-md-on-surface font-medium">
                        Đang phát: <strong class="text-md-primary">{{ currentPlayingTitle || 'Phim đã chọn' }}</strong>
                      </p>
                      <button
                        type="button"
                        class="w-full flex items-center justify-center gap-2 py-2 rounded-full bg-md-primary text-md-on-primary font-bold text-xs hover:bg-md-primary/90 transition-all shadow-md"
                        @click="$emit('openPlayer'); $emit('update:modelValue', false)"
                      >
                        <span class="material-symbols-rounded text-base">play_arrow</span>
                        Vào xem phim cùng phòng ngay
                      </button>
                    </div>

                    <div v-else class="text-center py-3 space-y-1">
                      <span class="material-symbols-rounded text-2xl text-md-on-surface-variant/60">schedule</span>
                      <p class="text-body-small text-md-on-surface-variant font-medium">
                        {{ isHost ? 'Bạn đang ở sảnh chờ. Hãy ra trang chủ chọn một bộ phim để cả phòng cùng xem!' : 'Chủ phòng đang chọn phim. Bạn chỉ cần ngồi chờ, phim sẽ tự động phát!' }}
                      </p>
                    </div>
                  </div>

                  <!-- Share section: LAN & Internet -->
                  <div class="space-y-3">
                    <div class="flex items-center justify-between">
                      <h4 class="text-label-medium font-bold text-md-on-surface">Chia sẻ liên kết sảnh</h4>
                      <div class="flex gap-1 text-[11px] font-semibold">
                        <button
                          type="button"
                          class="px-2.5 py-1 rounded-full transition-colors"
                          :class="shareTab === 'wifi' ? 'bg-md-primary text-md-on-primary' : 'text-md-on-surface-variant hover:bg-md-on-surface/10'"
                          @click="shareTab = 'wifi'"
                        >
                          Cùng Wi-Fi
                        </button>
                        <button
                          type="button"
                          class="px-2.5 py-1 rounded-full transition-colors"
                          :class="shareTab === 'internet' ? 'bg-md-primary text-md-on-primary' : 'text-md-on-surface-variant hover:bg-md-on-surface/10'"
                          @click="shareTab = 'internet'"
                        >
                          Internet (4G/5G)
                        </button>
                      </div>
                    </div>

                    <!-- Share Tab A: Wi-Fi -->
                    <div v-if="shareTab === 'wifi'" class="space-y-2">
                      <div class="flex justify-center py-1">
                        <div class="bg-white p-2.5 rounded-xl shadow">
                          <img :src="qrUrl" alt="Wi-Fi QR" width="130" height="130" class="rounded block" />
                        </div>
                      </div>
                      <div
                        v-for="(link, idx) in displayLanLinks.slice(0, 2)"
                        :key="link"
                        class="flex items-center justify-between bg-md-surface-container-highest/70 rounded-xl px-3 py-1.5 text-[11px] font-mono border border-md-outline-variant/30"
                      >
                        <span class="truncate mr-2">{{ link }}</span>
                        <button
                          type="button"
                          class="shrink-0 text-md-primary font-bold hover:underline"
                          @click="copyText(link, 'lan_' + idx)"
                        >
                          {{ copied === 'lan_' + idx ? 'Đã chép' : 'Chép' }}
                        </button>
                      </div>
                    </div>

                    <!-- Share Tab B: Internet Tunnel -->
                    <div v-else class="space-y-2">
                      <template v-if="tunnelUrl">
                        <div class="flex justify-center py-1">
                          <div class="bg-white p-2.5 rounded-xl shadow">
                            <img :src="tunnelQrUrl" alt="Tunnel QR" width="130" height="130" class="rounded block" />
                          </div>
                        </div>
                        <div class="flex items-center justify-between bg-md-tertiary-container/30 rounded-xl px-3 py-1.5 text-[11px] font-mono border border-md-tertiary/30">
                          <span class="truncate mr-2">{{ tunnelLink }}</span>
                          <button
                            type="button"
                            class="shrink-0 text-md-tertiary font-bold hover:underline"
                            @click="copyText(tunnelLink!, 'tunnel')"
                          >
                            {{ copied === 'tunnel' ? 'Đã chép' : 'Chép' }}
                          </button>
                        </div>
                      </template>
                      <template v-else-if="canUseInternetTunnel">
                        <div class="text-center py-4 space-y-2">
                          <p class="text-xs text-md-on-surface-variant">Tạo link HTTPS toàn cầu cho bạn bè ở xa</p>
                          <button
                            type="button"
                            :disabled="isTunnelStarting"
                            class="w-full py-2.5 rounded-full bg-md-tertiary-container text-md-on-tertiary-container font-bold text-xs"
                            @click="startTunnel"
                          >
                            {{ isTunnelStarting ? 'Đang kết nối Cloudflare...' : 'Bật Link Internet' }}
                          </button>
                        </div>
                      </template>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <!-- Footer Actions -->
          <div class="px-6 py-4 border-t border-md-outline-variant/40 bg-md-surface-container flex items-center justify-between shrink-0">
            <template v-if="isInParty">
              <button
                type="button"
                class="px-4 py-2 rounded-full bg-md-error/15 text-md-error font-bold text-xs hover:bg-md-error/25 transition-all"
                @click="$emit('leave'); $emit('update:modelValue', false)"
              >
                {{ isHost ? 'Giải tán phòng' : 'Rời phòng' }}
              </button>

              <button
                type="button"
                class="px-6 py-2.5 rounded-full bg-md-primary text-md-on-primary font-bold text-label-large hover:bg-md-primary/90 active:scale-95 transition-all shadow-md"
                @click="$emit('update:modelValue', false)"
              >
                {{ isHost ? 'Thu nhỏ & Chọn phim' : 'Đóng sảnh chờ' }}
              </button>
            </template>
            <template v-else>
              <button
                type="button"
                class="ml-auto px-6 py-2.5 rounded-full bg-md-surface-container-highest text-md-on-surface font-semibold text-label-large hover:bg-md-on-surface/10 active:scale-95 transition-all"
                @click="$emit('update:modelValue', false)"
              >
                Hủy
              </button>
            </template>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, watch } from 'vue'
import { API_BASE } from '@/lib/api'
import type { CreateRoomResponse, SystemContext, PartyMember } from '@/types/party'
import { partyClient, partyState } from '@/lib/party-client'
import { voiceEngine } from '@/lib/webrtc-voice'

const props = defineProps<{
  modelValue: boolean
  animeId?: string
  episodeId?: string
  initialPartyId?: string
  currentPlayingTitle?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  joined: [roomId: string, peerId: string]
  openPlayer: []
  leave: []
}>()

const activeEntryTab = ref<'create' | 'join'>('create')
const nickname = ref('')
const joinRoomCode = ref('')
const isSubmitting = ref(false)
const roomInfo = ref<CreateRoomResponse | null>(null)
const systemCtx = ref<SystemContext | null>(null)
const copied = ref<string | null>(null)
const qrError = ref(false)
const shareTab = ref<'wifi' | 'internet'>('wifi')

// Lobby state
const lobbyInputMsg = ref('')
const isLocalMuted = ref(false)
const isLocalDeafened = ref(false)

// Cloudflared & Tunnel
const isInstalling = ref(false)
const installProgress = ref(0)
const cloudflaredInstalled = ref(false)
const isTunnelStarting = ref(false)
const tunnelUrl = ref<string | null>(null)

const isInParty = computed(() => partyState.isConnected && !!partyState.room)
const currentRoom = computed(() => partyState.room)
const members = computed<PartyMember[]>(() => partyState.members)
const isHost = computed(() => partyState.selfMember?.isHost ?? false)
const hasActivePlayback = computed(() => Boolean(partyState.room?.playback?.animeId))

const inviteRoomId = computed(() => {
  if (props.initialPartyId) return props.initialPartyId
  if (typeof window !== 'undefined') {
    const params = new URLSearchParams(window.location.search)
    return params.get('party') || ''
  }
  return ''
})

const isHostMode = computed(() => {
  if (inviteRoomId.value) return false
  return activeEntryTab.value === 'create'
})

const targetRoomId = computed(() => {
  return inviteRoomId.value || joinRoomCode.value.trim()
})

const canUseInternetTunnel = computed(() => {
  if (!systemCtx.value) return true
  return systemCtx.value.isDesktop !== false
})

const displayLanLinks = computed(() => {
  if (roomInfo.value) {
    return [roomInfo.value.localLink, ...(roomInfo.value.lanLinks ?? [])]
  }
  if (typeof window !== 'undefined' && currentRoom.value) {
    return [`http://${window.location.host}/?party=${currentRoom.value.id}`]
  }
  return []
})

const primaryShareLink = computed(() =>
  tunnelLink.value || displayLanLinks.value[1] || displayLanLinks.value[0] || ''
)

const qrUrl = computed(() => {
  const link = displayLanLinks.value[1] || displayLanLinks.value[0] || ''
  if (!link || qrError.value) return ''
  return `https://api.qrserver.com/v1/create-qr-code/?size=180x180&data=${encodeURIComponent(link)}`
})

const tunnelLink = computed(() => {
  const roomId = currentRoom.value?.id || roomInfo.value?.roomId
  return tunnelUrl.value && roomId
    ? `${tunnelUrl.value}/?party=${roomId}`
    : null
})

const tunnelQrUrl = computed(() =>
  tunnelLink.value
    ? `https://api.qrserver.com/v1/create-qr-code/?size=180x180&data=${encodeURIComponent(tunnelLink.value)}`
    : ''
)

async function fetchSystemContext() {
  try {
    const res = await fetch(`${API_BASE}/system/context`)
    if (res.ok) {
      const data = (await res.json()) as SystemContext
      systemCtx.value = data
      if (data.cloudflaredStatus === 'ready') {
        cloudflaredInstalled.value = true
      }
    }
  } catch (err) {
    console.warn('Could not fetch system context:', err)
  }
}

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      fetchSystemContext()
      if (inviteRoomId.value) {
        activeEntryTab.value = 'join'
        joinRoomCode.value = inviteRoomId.value
      }
    }
  },
  { immediate: true }
)

onMounted(() => {
  fetchSystemContext()
})

async function handleEntrySubmit() {
  if (!nickname.value.trim() || isSubmitting.value) return
  isSubmitting.value = true

  try {
    if (isHostMode.value) {
      // Create new party room (Host)
      const res = await fetch(`${API_BASE}/party/create`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          nickname: nickname.value.trim(),
          animeId: props.animeId,
          episodeId: props.episodeId,
        }),
      })
      if (!res.ok) throw new Error(await res.text())
      const data = (await res.json()) as CreateRoomResponse
      roomInfo.value = data

      partyClient.connect(data.roomId, nickname.value.trim(), data.hostPeerId)
      emit('joined', data.roomId, data.hostPeerId)

      if (data.tunnelRunning && data.tunnelLink) {
        tunnelUrl.value = data.tunnelLink.replace(`/?party=${data.roomId}`, '')
      }
    } else {
      // Join existing party room (Guest)
      const roomId = targetRoomId.value.toUpperCase()
      partyClient.connect(roomId, nickname.value.trim())
      emit('joined', roomId, '')
    }
  } catch (err) {
    console.error('Lỗi khi vào phòng xem chung:', err)
    alert('Không thể kết nối vào phòng. Vui lòng kiểm tra lại mã phòng.')
  } finally {
    isSubmitting.value = false
  }
}

function kickMember(peerId: string) {
  if (confirm('Bạn có chắc chắn muốn đá thành viên này khỏi sảnh không?')) {
    partyClient.kickMember(peerId)
  }
}

async function joinVoiceChat() {
  try {
    await voiceEngine.init(
      () => {},
      (speaking) => {
        partyClient.sendVoiceSpeaking(speaking)
      }
    )
    isLocalMuted.value = false
  } catch (err) {
    console.warn('Microphone permission or voice init failed:', err)
    alert('Vui lòng cho phép quyền truy cập Micro trên trình duyệt để sử dụng Voice Chat.')
  }
}

async function toggleLocalMic() {
  if (!partyState.isVoiceConnected) {
    await joinVoiceChat()
    return
  }
  isLocalMuted.value = !isLocalMuted.value
  voiceEngine.setMuted(isLocalMuted.value)
}

function toggleLocalDeafen() {
  isLocalDeafened.value = !isLocalDeafened.value
  voiceEngine.setDeafened(isLocalDeafened.value)
}

function sendLobbyMessage() {
  const text = lobbyInputMsg.value.trim()
  if (!text) return
  partyClient.sendChat(text, 0)
  lobbyInputMsg.value = ''
}

async function startTunnel() {
  isTunnelStarting.value = true
  try {
    const res = await fetch(`${API_BASE}/party/tunnel/start`, { method: 'POST' })
    const data = (await res.json()) as { ok: boolean; tunnelUrl?: string }
    if (data.ok && data.tunnelUrl) tunnelUrl.value = data.tunnelUrl
  } catch {
    /* ignore */
  } finally {
    isTunnelStarting.value = false
  }
}

async function copyText(text: string, key?: string) {
  const id = key || text
  let copiedOk = false

  try {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
      await navigator.clipboard.writeText(text)
      copiedOk = true
    }
  } catch {
    /* fallback */
  }

  if (!copiedOk) {
    try {
      const el = document.createElement('textarea')
      el.value = text
      el.setAttribute('readonly', '')
      el.style.position = 'fixed'
      el.style.left = '-9999px'
      el.style.top = '-9999px'
      document.body.appendChild(el)
      el.select()
      el.setSelectionRange(0, 99999)
      copiedOk = document.execCommand('copy')
      document.body.removeChild(el)
    } catch {
      /* ignore */
    }
  }

  copied.value = id
  setTimeout(() => {
    if (copied.value === id) copied.value = null
  }, 2200)
}
</script>

<style scoped>
.party-dialog-enter-active,
.party-dialog-leave-active {
  transition: opacity 0.25s cubic-bezier(0.2, 0, 0, 1);
}
.party-dialog-enter-active > div:last-child,
.party-dialog-leave-active > div:last-child {
  transition: transform 0.3s cubic-bezier(0.05, 0.7, 0.1, 1), opacity 0.25s;
}
.party-dialog-enter-from,
.party-dialog-leave-to {
  opacity: 0;
}
.party-dialog-enter-from > div:last-child,
.party-dialog-leave-to > div:last-child {
  transform: scale(0.95) translateY(12px);
  opacity: 0;
}
</style>
