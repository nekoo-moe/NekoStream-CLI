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

        <!-- Dialog surface (Horizontal rectangle layout, expandable with sidebar) -->
        <div
          class="relative w-full max-h-[92vh] bg-md-surface-container-high rounded-[28px] shadow-2xl flex flex-col border border-md-outline-variant/40 overflow-hidden transition-all duration-300"
          :class="isInParty ? 'max-w-5xl h-[650px]' : 'max-w-lg'"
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

            <div class="flex items-center gap-2">
              <button
                type="button"
                class="w-10 h-10 rounded-full hover:bg-md-on-surface/10 text-md-on-surface-variant flex items-center justify-center transition-colors"
                title="Đóng"
                @click="$emit('update:modelValue', false)"
              >
                <span class="material-symbols-rounded">close</span>
              </button>
            </div>
          </div>

          <!-- Body Content Area -->
          <div class="flex-1 min-h-0 flex flex-col md:flex-row overflow-hidden">
            <!-- ───────────────────────────────────────────────────────────── -->
            <!-- CASE 1: NOT IN PARTY (Create or Join Mode)                   -->
            <!-- ───────────────────────────────────────────────────────────── -->
            <div v-if="!isInParty" class="p-5 sm:p-6 overflow-y-auto touch-scroll flex-1 space-y-5 py-2">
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
                <label class="text-label-medium text-md-on-surface-variant mb-1.5 block font-medium">Mã phòng hoặc Link chia sẻ</label>
                <input
                  v-model="joinRoomCode"
                  type="text"
                  placeholder="Ví dụ: NEKO-87UBKT hoặc dán link Cloudflare"
                  class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-medium font-mono text-md-on-surface outline-none border border-md-outline-variant focus:border-md-primary transition-colors"
                />
              </div>

              <!-- Nickname input with duplicate validation helper -->
              <div>
                <label class="text-label-medium text-md-on-surface-variant mb-1.5 block font-medium">Tên hiển thị của bạn</label>
                <input
                  v-model="nickname"
                  type="text"
                  maxlength="20"
                  placeholder="Nhập tên (ví dụ: Neko, heiznerd...)"
                  class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-large text-md-on-surface outline-none border transition-colors"
                  :class="nickname.trim().length === 1 ? 'border-md-error focus:border-md-error' : 'border-md-outline-variant focus:border-md-primary'"
                  @keydown.enter="handleEntrySubmit"
                />
                <p v-if="nickname.trim().length === 1" class="text-[11px] text-md-error mt-1.5 font-medium flex items-center gap-1">
                  <span class="material-symbols-rounded text-xs">info</span>
                  Tên hiển thị cần tối thiểu 2 ký tự
                </p>
                <p v-else class="text-[11px] text-md-on-surface-variant/75 mt-1.5 flex items-center gap-1">
                  <span class="material-symbols-rounded text-xs">verified_user</span>
                  Tên từ 2 - 20 ký tự. Hệ thống tự động kiểm tra và phân biệt tên nếu trùng với thành viên khác.
                </p>
              </div>

              <!-- Submit button -->
              <button
                type="button"
                :disabled="nickname.trim().length < 2 || isSubmitting || (activeEntryTab === 'join' && !targetRoomId)"
                class="w-full flex items-center justify-center gap-2 bg-md-primary text-md-on-primary rounded-full py-3.5 font-bold text-label-large disabled:opacity-40 hover:bg-md-primary/90 active:scale-[.98] transition-all shadow-lg shadow-md-primary/20"
                @click="handleEntrySubmit"
              >
                <span class="material-symbols-rounded text-xl">{{ isHostMode ? 'add' : 'login' }}</span>
                {{ isSubmitting ? 'Đang kết nối...' : (isHostMode ? 'Tạo phòng xem chung' : 'Vào sảnh xem chung') }}
              </button>
            </div>

            <!-- ───────────────────────────────────────────────────────────── -->
            <!-- CASE 2: IN PARTY (Left Navigation Rail + Content Tabs)        -->
            <!-- ───────────────────────────────────────────────────────────── -->
            <template v-else>
              <!-- Left Sidebar Navigation Rail -->
              <nav
                class="w-full md:w-56 shrink-0 bg-md-surface-container border-b md:border-b-0 md:border-r border-md-outline-variant/40 flex flex-row md:flex-col justify-between p-3 gap-2 overflow-x-auto md:overflow-y-auto select-none"
                aria-label="Thanh điều hướng sảnh"
              >
                <!-- Nav Links -->
                <div class="flex flex-row md:flex-col gap-1.5 flex-1">
                  <!-- Tab 1: Sảnh phòng -->
                  <button
                    type="button"
                    class="flex items-center gap-3 px-3.5 py-2.5 rounded-2xl text-left transition-all text-label-large font-bold"
                    :class="activePartyTab === 'overview'
                      ? 'bg-md-primary text-md-on-primary shadow-sm'
                      : 'text-md-on-surface-variant hover:bg-md-surface-container-highest hover:text-md-on-surface'"
                    @click="activePartyTab = 'overview'"
                  >
                    <span class="material-symbols-rounded text-xl">groups</span>
                    <div class="hidden md:block min-w-0">
                      <p class="truncate leading-tight">Sảnh phòng</p>
                      <p class="text-[10px] opacity-75 font-normal truncate">Thành viên & Chia sẻ</p>
                    </div>
                  </button>

                  <!-- Tab 2: Trò chuyện -->
                  <button
                    type="button"
                    class="flex items-center justify-between px-3.5 py-2.5 rounded-2xl text-left transition-all text-label-large font-bold"
                    :class="activePartyTab === 'chat'
                      ? 'bg-md-primary text-md-on-primary shadow-sm'
                      : 'text-md-on-surface-variant hover:bg-md-surface-container-highest hover:text-md-on-surface'"
                    @click="activePartyTab = 'chat'"
                  >
                    <div class="flex items-center gap-3 min-w-0">
                      <span class="material-symbols-rounded text-xl">forum</span>
                      <div class="hidden md:block min-w-0">
                        <p class="truncate leading-tight">Trò chuyện</p>
                        <p class="text-[10px] opacity-75 font-normal truncate">Tin nhắn sảnh</p>
                      </div>
                    </div>
                    <span
                      v-if="partyState.chatMessages.length > 0"
                      class="px-2 py-0.5 rounded-full text-[10px] font-bold shrink-0 ml-1"
                      :class="activePartyTab === 'chat' ? 'bg-white/20 text-white' : 'bg-md-primary/15 text-md-primary'"
                    >
                      {{ partyState.chatMessages.length }}
                    </span>
                  </button>

                  <!-- Tab 3: Voice Chat -->
                  <button
                    type="button"
                    class="flex items-center justify-between px-3.5 py-2.5 rounded-2xl text-left transition-all text-label-large font-bold"
                    :class="activePartyTab === 'voice'
                      ? 'bg-md-primary text-md-on-primary shadow-sm'
                      : 'text-md-on-surface-variant hover:bg-md-surface-container-highest hover:text-md-on-surface'"
                    @click="activePartyTab = 'voice'"
                  >
                    <div class="flex items-center gap-3 min-w-0">
                      <span class="material-symbols-rounded text-xl">mic</span>
                      <div class="hidden md:block min-w-0">
                        <p class="truncate leading-tight">Voice Chat</p>
                        <p class="text-[10px] opacity-75 font-normal truncate">Thoại trực tiếp</p>
                      </div>
                    </div>
                    <span
                      v-if="partyState.isVoiceConnected"
                      class="w-2.5 h-2.5 rounded-full bg-md-tertiary animate-pulse shrink-0 ml-1"
                      title="Voice đang kết nối"
                    />
                  </button>
                </div>

                <!-- Bottom Voice Quick Pill (Desktop Rail bottom) -->
                <div class="hidden md:block pt-3 border-t border-md-outline-variant/30 space-y-2">
                  <div class="p-2.5 rounded-2xl bg-md-surface-container-highest/60 border border-md-outline-variant/20 space-y-2">
                    <div class="flex items-center justify-between text-xs">
                      <div class="flex items-center gap-1.5 min-w-0">
                        <span
                          class="w-2 h-2 rounded-full shrink-0"
                          :class="partyState.isVoiceConnected ? 'bg-md-tertiary animate-pulse' : 'bg-md-on-surface-variant/40'"
                        />
                        <span class="font-bold truncate text-[11px] text-md-on-surface">
                          {{ partyState.isVoiceConnected ? 'Đã vào Voice' : 'Chưa vào Voice' }}
                        </span>
                      </div>
                      <span
                        v-if="partyState.isVoiceConnected"
                        class="text-[10px] font-mono text-md-on-surface-variant"
                      >
                        {{ isLocalMuted ? 'MUTE' : 'ON' }}
                      </span>
                    </div>

                    <div v-if="!partyState.isVoiceConnected">
                      <button
                        type="button"
                        class="w-full py-1.5 rounded-xl bg-md-primary/15 text-md-primary hover:bg-md-primary hover:text-md-on-primary font-bold text-[11px] transition-all flex items-center justify-center gap-1"
                        @click="joinVoiceChat"
                      >
                        <span class="material-symbols-rounded text-sm">mic</span>
                        Vào Voice
                      </button>
                    </div>

                    <div v-else class="flex items-center gap-1.5">
                      <button
                        type="button"
                        class="flex-1 py-1 rounded-xl flex items-center justify-center gap-1 text-[11px] font-bold transition-all"
                        :class="isLocalMuted ? 'bg-md-error/20 text-md-error' : 'bg-md-primary/15 text-md-primary hover:bg-md-primary/25'"
                        @click="toggleLocalMic"
                        :title="isLocalMuted ? 'Bật micro' : 'Tắt micro'"
                      >
                        <span class="material-symbols-rounded text-sm">{{ isLocalMuted ? 'mic_off' : 'mic' }}</span>
                        {{ isLocalMuted ? 'Bật Mic' : 'Tắt Mic' }}
                      </button>
                      <button
                        type="button"
                        class="w-7 h-7 rounded-xl bg-md-error/15 text-md-error hover:bg-md-error/25 flex items-center justify-center transition-all shrink-0"
                        title="Rời phòng Voice"
                        @click="leaveVoiceChat"
                      >
                        <span class="material-symbols-rounded text-sm">call_end</span>
                      </button>
                    </div>
                  </div>
                </div>
              </nav>

              <!-- Main Content: switches between Overview, Chat, and Voice -->
              <div class="flex-1 min-w-0 min-h-0 flex flex-col overflow-hidden bg-md-surface-container-high">
                <!-- ───────────────────────────────────────────────────────── -->
                <!-- TAB 1: SẢNH PHÒNG (Overview: Members & Links)              -->
                <!-- ───────────────────────────────────────────────────────── -->
                <div
                  v-if="activePartyTab === 'overview'"
                  class="flex-1 min-w-0 p-5 sm:p-6 overflow-y-auto touch-scroll space-y-5"
                >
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

                  <!-- Two Columns (Spacious Members List + Film & Share Links) -->
                  <div class="grid grid-cols-1 md:grid-cols-2 gap-5">
                    <!-- Column 1: Members List -->
                    <div class="bg-md-surface-container rounded-3xl p-5 border border-md-outline-variant/40 flex flex-col justify-between space-y-4">
                      <div>
                        <div class="flex items-center justify-between mb-3">
                          <div class="flex items-center gap-2">
                            <span class="material-symbols-rounded text-md-primary">group</span>
                            <h3 class="text-title-medium font-bold text-md-on-surface">Thành viên trong phòng</h3>
                          </div>
                          <span class="px-2.5 py-0.5 rounded-full text-label-small font-bold bg-md-primary/15 text-md-primary">
                            {{ members.length }} người
                          </span>
                        </div>

                        <!-- Members List (Full Height & Spacious) -->
                        <div class="space-y-2.5 max-h-[380px] overflow-y-auto touch-scroll pr-1">
                          <div
                            v-for="m in members"
                            :key="m.peerId"
                            class="flex items-center justify-between p-3 rounded-2xl bg-md-surface-container-highest/60 border border-md-outline-variant/20 transition-all hover:bg-md-surface-container-highest"
                          >
                            <div class="flex items-center gap-3 min-w-0">
                              <div
                                class="w-10 h-10 rounded-full flex items-center justify-center font-bold text-sm shrink-0"
                                :class="[
                                  m.isHost ? 'bg-md-primary text-md-on-primary' : 'bg-md-secondary-container text-md-on-secondary-container',
                                  (m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'ring-2 ring-md-tertiary ring-offset-2 ring-offset-md-surface-container animate-pulse' : ''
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
                                <p class="text-xs text-md-on-surface-variant">
                                  {{ (m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'Đang nói...' : (m.micMuted ? 'Đã tắt mic' : 'Đang nghe') }}
                                </p>
                              </div>
                            </div>

                            <div class="flex items-center gap-1.5 shrink-0">
                              <span
                                class="material-symbols-rounded text-lg"
                                :class="m.micMuted ? 'text-md-error' : ((m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'text-md-tertiary animate-pulse' : 'text-md-on-surface-variant')"
                              >
                                {{ m.micMuted ? 'mic_off' : 'mic' }}
                              </span>
                              <button
                                v-if="isHost && !m.isHost"
                                type="button"
                                class="w-8 h-8 flex items-center justify-center rounded-full text-md-error hover:bg-md-error/15 active:scale-90 transition-all ml-1"
                                title="Đá khỏi phòng"
                                @click="kickMember(m.peerId)"
                              >
                                <span class="material-symbols-rounded text-sm">person_remove</span>
                              </button>
                            </div>
                          </div>
                        </div>
                      </div>

                      <!-- Navigation shortcut to Chat / Voice -->
                      <div class="flex gap-2">
                        <button
                          type="button"
                          class="flex-1 py-2 px-3 rounded-2xl bg-md-surface-container-highest hover:bg-md-primary/15 text-md-on-surface hover:text-md-primary text-xs font-bold transition-all flex items-center justify-center gap-1.5"
                          @click="activePartyTab = 'chat'"
                        >
                          <span class="material-symbols-rounded text-base">forum</span>
                          Mở Trò chuyện
                        </button>
                        <button
                          type="button"
                          class="flex-1 py-2 px-3 rounded-2xl bg-md-surface-container-highest hover:bg-md-primary/15 text-md-on-surface hover:text-md-primary text-xs font-bold transition-all flex items-center justify-center gap-1.5"
                          @click="activePartyTab = 'voice'"
                        >
                          <span class="material-symbols-rounded text-base">mic</span>
                          Mở Voice Chat
                        </button>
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
                            class="w-full flex items-center justify-center gap-2 py-2.5 rounded-full bg-md-primary text-md-on-primary font-bold text-xs hover:bg-md-primary/90 transition-all shadow-md"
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
                          <div class="flex gap-1 p-0.5 bg-md-surface-container-highest rounded-full text-label-small">
                            <button
                              type="button"
                              class="px-2.5 py-1 rounded-full transition-colors cursor-pointer"
                              :class="shareTab === 'internet' ? 'bg-md-primary text-md-on-primary font-bold' : 'text-md-on-surface-variant hover:bg-md-on-surface/10'"
                              @click="shareTab = 'internet'"
                            >
                              Cloudflare (Toàn cầu)
                            </button>
                            <button
                              type="button"
                              class="px-2.5 py-1 rounded-full transition-colors cursor-pointer"
                              :class="shareTab === 'wifi' ? 'bg-md-primary text-md-on-primary font-bold' : 'text-md-on-surface-variant hover:bg-md-on-surface/10'"
                              @click="shareTab = 'wifi'"
                            >
                              Cùng Wi-Fi
                            </button>
                            <button
                              type="button"
                              class="px-2.5 py-1 rounded-full transition-colors flex items-center gap-1 cursor-pointer"
                              :class="shareTab === 'tailscale' ? 'bg-md-primary text-md-on-primary font-bold' : 'text-md-on-surface-variant hover:bg-md-on-surface/10'"
                              @click="shareTab = 'tailscale'"
                            >
                              <span
                                v-if="tailscaleInfo?.active"
                                class="w-1.5 h-1.5 rounded-full bg-md-tertiary"
                              />
                              Tailscale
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

                        <!-- Share Tab B: Tailscale Inter-connectivity -->
                        <div v-else-if="shareTab === 'tailscale'" class="space-y-2">
                          <template v-if="tailscaleLink">
                            <div class="flex justify-center py-1">
                              <div class="bg-white p-2.5 rounded-xl shadow">
                                <img :src="tailscaleQrUrl" alt="Tailscale QR" width="130" height="130" class="rounded block" />
                              </div>
                            </div>
                            <div class="space-y-1.5">
                              <div
                                class="flex items-center justify-between bg-md-surface-container-highest/70 rounded-xl px-3 py-1.5 text-[11px] font-mono border border-md-outline-variant/30"
                              >
                                <div class="flex items-center gap-1.5 min-w-0 mr-2">
                                  <span class="text-[9px] uppercase px-1.5 py-0.5 rounded bg-md-primary/20 text-md-primary font-bold">IP</span>
                                  <span class="truncate">{{ tailscaleLink }}</span>
                                </div>
                                <button
                                  type="button"
                                  class="shrink-0 text-md-primary font-bold hover:underline"
                                  @click="copyText(tailscaleLink!, 'tailscale_ip')"
                                >
                                  {{ copied === 'tailscale_ip' ? 'Đã chép' : 'Chép' }}
                                </button>
                              </div>

                              <div
                                v-if="tailscaleMagicDnsLink"
                                class="flex items-center justify-between bg-md-surface-container-highest/70 rounded-xl px-3 py-1.5 text-[11px] font-mono border border-md-outline-variant/30"
                              >
                                <div class="flex items-center gap-1.5 min-w-0 mr-2">
                                  <span class="text-[9px] uppercase px-1.5 py-0.5 rounded bg-md-tertiary/20 text-md-tertiary font-bold">DNS</span>
                                  <span class="truncate">{{ tailscaleMagicDnsLink }}</span>
                                </div>
                                <button
                                  type="button"
                                  class="shrink-0 text-md-primary font-bold hover:underline"
                                  @click="copyText(tailscaleMagicDnsLink!, 'tailscale_dns')"
                                >
                                  {{ copied === 'tailscale_dns' ? 'Đã chép' : 'Chép' }}
                                </button>
                              </div>
                            </div>
                            <div class="flex items-center justify-between text-[11px] text-md-on-surface-variant pt-1 px-1">
                              <span class="flex items-center gap-1 text-md-tertiary font-medium">
                                <span class="w-1.5 h-1.5 rounded-full bg-md-tertiary inline-block" />
                                Tailnet: {{ tailscaleInfo?.nodeName || 'Đang hoạt động' }}
                              </span>
                              <span>P2P nội bộ Tailscale</span>
                            </div>
                          </template>

                          <template v-else>
                            <div class="text-center py-4 px-2 space-y-3 bg-md-surface-container-highest/40 rounded-2xl border border-md-outline-variant/30">
                              <div class="w-10 h-10 mx-auto rounded-full bg-md-primary/10 text-md-primary flex items-center justify-center">
                                <span class="material-symbols-rounded text-2xl">hub</span>
                              </div>
                              <div class="space-y-1">
                                <p class="text-xs font-bold text-md-on-surface">Kết nối liên thông P2P với Tailscale</p>
                                <p class="text-[11px] text-md-on-surface-variant leading-relaxed">
                                  Cho phép bạn bè cùng mạng Tailnet xem chung siêu mượt từ xa, độ trễ cực thấp, không cần mở port hay Cloudflare.
                                </p>
                              </div>
                              <div class="pt-1 flex items-center justify-center gap-2">
                                <a
                                  href="https://tailscale.com/download"
                                  target="_blank"
                                  rel="noopener"
                                  class="px-3 py-1.5 rounded-xl bg-md-primary text-md-on-primary text-xs font-bold hover:bg-md-primary/90 transition-all inline-flex items-center gap-1"
                                >
                                  <span class="material-symbols-rounded text-sm">download</span>
                                  Tải Tailscale
                                </a>
                                <button
                                  type="button"
                                  class="px-3 py-1.5 rounded-xl bg-md-surface-container-highest text-md-on-surface text-xs font-bold hover:bg-md-primary/10 hover:text-md-primary transition-all inline-flex items-center gap-1"
                                  @click="fetchSystemContext"
                                >
                                  <span class="material-symbols-rounded text-sm">refresh</span>
                                  Kiểm tra lại
                                </button>
                              </div>
                            </div>
                          </template>
                        </div>

                        <!-- Share Tab C: Internet Tunnel -->
                        <div v-else class="space-y-2">
                          <template v-if="tunnelLink">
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
                                class="w-full py-2.5 rounded-full bg-md-tertiary-container text-md-on-tertiary-container font-bold text-xs hover:brightness-110 active:scale-95 transition-all shadow"
                                @click="startTunnel"
                              >
                                {{ isTunnelStarting ? 'Đang kết nối Cloudflare...' : 'Bật Link Internet' }}
                              </button>
                            </div>
                          </template>
                          <template v-else>
                            <div class="text-center py-4 space-y-2 bg-md-surface-container-highest/40 rounded-2xl p-3 border border-md-outline-variant/30">
                              <span class="material-symbols-rounded text-2xl text-md-on-surface-variant/60">cloud_off</span>
                              <p class="text-xs text-md-on-surface-variant font-medium">
                                Chủ phòng chưa kích hoạt link Internet (4G/5G). Hãy liên hệ chủ phòng nếu bạn muốn mời bạn bè từ xa.
                              </p>
                            </div>
                          </template>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>

                <!-- ───────────────────────────────────────────────────────── -->
                <!-- TAB 2: TRÒ CHUYỆN (Dedicated Full Chat View)              -->
                <!-- ───────────────────────────────────────────────────────── -->
                <div
                  v-else-if="activePartyTab === 'chat'"
                  class="flex-1 min-h-0 flex flex-col bg-md-surface-container/30"
                >
                  <div class="px-6 py-3.5 border-b border-md-outline-variant/40 bg-md-surface-container flex items-center justify-between shrink-0">
                    <div class="flex items-center gap-2">
                      <span class="material-symbols-rounded text-md-primary">forum</span>
                      <h3 class="text-title-medium font-bold text-md-on-surface">Trò chuyện trong phòng</h3>
                    </div>
                    <span class="text-xs text-md-on-surface-variant">
                      {{ partyState.chatMessages.length }} tin nhắn
                    </span>
                  </div>

                  <div
                    ref="chatContainer"
                    class="flex-1 overflow-y-auto p-5 sm:p-6 space-y-3.5 touch-scroll"
                  >
                    <div
                      v-if="partyState.chatMessages.length === 0"
                      class="h-full flex flex-col items-center justify-center text-center text-md-on-surface-variant/70 p-6 space-y-2"
                    >
                      <span class="material-symbols-rounded text-4xl opacity-40">chat</span>
                      <p class="font-bold text-body-medium">Chưa có tin nhắn nào trong phòng</p>
                      <p class="text-xs">Hãy gửi lời chào hoặc bàn luận về phim cùng bạn bè!</p>
                    </div>

                    <div
                      v-for="(msg, idx) in partyState.chatMessages"
                      :key="idx"
                      class="flex flex-col"
                      :class="msg.isSelf ? 'items-end' : 'items-start'"
                    >
                      <div class="flex items-center gap-1.5 mb-1 px-1">
                        <span class="font-bold text-xs text-md-on-surface-variant">{{ msg.nickname }}</span>
                        <span class="text-[10px] text-md-on-surface-variant/60">{{ formatMsgTime(msg.timestamp) }}</span>
                      </div>
                      <div
                        class="max-w-[75%] rounded-2xl px-4 py-2.5 text-body-medium break-words leading-relaxed shadow-sm"
                        :class="msg.isSelf
                          ? 'bg-md-primary text-md-on-primary rounded-br-xs'
                          : 'bg-md-surface-container-highest text-md-on-surface rounded-bl-xs border border-md-outline-variant/20'"
                      >
                        {{ msg.text }}
                      </div>
                    </div>
                  </div>

                  <!-- Text Chat Input -->
                  <form
                    class="p-4 border-t border-md-outline-variant/40 bg-md-surface-container flex items-center gap-3 shrink-0"
                    @submit.prevent="sendLobbyMessage"
                  >
                    <input
                      v-model="lobbyInputMsg"
                      type="text"
                      maxlength="200"
                      placeholder="Nhắn tin cho cả phòng..."
                      class="flex-1 bg-md-surface-container-highest rounded-full px-5 py-3 text-body-medium text-md-on-surface outline-none border border-transparent focus:border-md-primary transition-colors"
                    />
                    <button
                      type="submit"
                      :disabled="!lobbyInputMsg.trim()"
                      class="px-5 py-3 flex items-center justify-center gap-1.5 rounded-full bg-md-primary text-md-on-primary font-bold text-label-large disabled:opacity-40 hover:bg-md-primary/90 active:scale-95 transition-all shrink-0 shadow-md"
                      title="Gửi tin nhắn"
                    >
                      <span class="material-symbols-rounded text-lg">send</span>
                      <span>Gửi</span>
                    </button>
                  </form>
                </div>

                <!-- ───────────────────────────────────────────────────────── -->
                <!-- TAB 3: VOICE CHAT (Dedicated Full Voice View)             -->
                <!-- ───────────────────────────────────────────────────────── -->
                <div
                  v-else-if="activePartyTab === 'voice'"
                  class="flex-1 min-h-0 p-5 sm:p-6 overflow-y-auto touch-scroll space-y-5"
                >
                  <div class="bg-md-surface-container rounded-3xl p-6 border border-md-outline-variant/40 space-y-5">
                    <div class="flex items-center justify-between border-b border-md-outline-variant/30 pb-4">
                      <div class="flex items-center gap-3">
                        <div
                          class="w-12 h-12 rounded-2xl flex items-center justify-center"
                          :class="partyState.isVoiceConnected ? 'bg-md-tertiary-container text-md-on-tertiary-container' : 'bg-md-surface-container-highest text-md-on-surface-variant'"
                        >
                          <span class="material-symbols-rounded text-2xl">record_voice_over</span>
                        </div>
                        <div>
                          <h3 class="text-title-medium font-bold text-md-on-surface">Đàm thoại thoại trực tiếp (Voice Chat)</h3>
                          <p class="text-body-small text-md-on-surface-variant">
                            Mạng P2P Mesh WebRTC chất lượng cao, độ trễ cực thấp (&lt; 50ms)
                          </p>
                        </div>
                      </div>

                      <span
                        class="px-3 py-1 rounded-full text-label-medium font-bold flex items-center gap-2"
                        :class="partyState.isVoiceConnected ? 'bg-md-tertiary/20 text-md-tertiary' : 'bg-md-surface-container-highest text-md-on-surface-variant'"
                      >
                        <span
                          class="w-2.5 h-2.5 rounded-full"
                          :class="partyState.isVoiceConnected ? 'bg-md-tertiary animate-pulse' : 'bg-md-on-surface-variant/40'"
                        />
                        {{ partyState.isVoiceConnected ? 'Đang kết nối' : 'Chưa tham gia' }}
                      </span>
                    </div>

                    <!-- Voice Big Action Control -->
                    <div class="py-4 flex flex-col items-center justify-center text-center space-y-4">
                      <div v-if="!partyState.isVoiceConnected">
                        <button
                          type="button"
                          class="px-8 py-4 rounded-full bg-md-primary text-md-on-primary font-bold text-title-small hover:bg-md-primary/90 active:scale-95 transition-all shadow-xl shadow-md-primary/30 flex items-center gap-3"
                          @click="joinVoiceChat"
                        >
                          <span class="material-symbols-rounded text-2xl">mic</span>
                          Tham gia Voice Chat phòng ngay
                        </button>
                        <p class="text-xs text-md-on-surface-variant mt-2">Trình duyệt sẽ yêu cầu cấp quyền sử dụng Micro</p>
                      </div>

                      <div v-else class="flex flex-wrap items-center justify-center gap-3">
                        <!-- Toggle Mic -->
                        <button
                          type="button"
                          class="px-6 py-3.5 rounded-2xl flex items-center gap-2 text-label-large font-bold transition-all shadow-md"
                          :class="isLocalMuted ? 'bg-md-error text-md-on-error' : 'bg-md-primary text-md-on-primary hover:bg-md-primary/90'"
                          @click="toggleLocalMic"
                        >
                          <span class="material-symbols-rounded text-xl">{{ isLocalMuted ? 'mic_off' : 'mic' }}</span>
                          {{ isLocalMuted ? 'Bật Micro' : 'Tắt Micro' }}
                        </button>

                        <!-- Toggle Deafen -->
                        <button
                          type="button"
                          class="px-6 py-3.5 rounded-2xl flex items-center gap-2 text-label-large font-bold transition-all border border-md-outline-variant/40"
                          :class="isLocalDeafened ? 'bg-md-error/20 text-md-error border-md-error/40' : 'bg-md-surface-container-highest text-md-on-surface hover:bg-md-surface-container-highest/80'"
                          @click="toggleLocalDeafen"
                        >
                          <span class="material-symbols-rounded text-xl">{{ isLocalDeafened ? 'volume_off' : 'volume_up' }}</span>
                          {{ isLocalDeafened ? 'Bật âm thanh phòng' : 'Tắt âm thanh phòng' }}
                        </button>

                        <!-- Disconnect Voice -->
                        <button
                          type="button"
                          class="px-6 py-3.5 rounded-2xl bg-md-error/15 text-md-error hover:bg-md-error/25 font-bold text-label-large transition-all flex items-center gap-2"
                          @click="leaveVoiceChat"
                        >
                          <span class="material-symbols-rounded text-xl">call_end</span>
                          Rời Voice
                        </button>
                      </div>
                    </div>

                    <!-- Speaking Members Live Monitor -->
                    <div class="border-t border-md-outline-variant/30 pt-4 space-y-3">
                      <h4 class="text-label-large font-bold text-md-on-surface flex items-center gap-2">
                        <span class="material-symbols-rounded text-md-primary">record_voice_over</span>
                        Thành viên trong kênh Voice
                      </h4>

                      <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div
                          v-for="m in members"
                          :key="m.peerId"
                          class="p-3.5 rounded-2xl bg-md-surface-container-highest/60 border border-md-outline-variant/30 flex items-center justify-between transition-all"
                          :class="(m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'border-md-tertiary bg-md-tertiary-container/10' : ''"
                        >
                          <div class="flex items-center gap-3 min-w-0">
                            <div
                              class="w-10 h-10 rounded-full flex items-center justify-center font-bold text-sm shrink-0"
                              :class="[
                                m.isHost ? 'bg-md-primary text-md-on-primary' : 'bg-md-secondary-container text-md-on-secondary-container',
                                (m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'ring-2 ring-md-tertiary animate-pulse' : ''
                              ]"
                            >
                              {{ m.nickname.charAt(0).toUpperCase() }}
                            </div>
                            <div class="min-w-0">
                              <p class="text-body-medium font-semibold text-md-on-surface truncate">{{ m.nickname }}</p>
                              <p class="text-xs text-md-on-surface-variant">
                                {{ (m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'Đang nói...' : (m.micMuted ? 'Đã tắt mic' : 'Đang lắng nghe') }}
                              </p>
                            </div>
                          </div>

                          <span
                            class="material-symbols-rounded text-xl"
                            :class="m.micMuted ? 'text-md-error' : ((m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'text-md-tertiary animate-pulse' : 'text-md-on-surface-variant')"
                          >
                            {{ m.micMuted ? 'mic_off' : 'mic' }}
                          </span>
                        </div>
                      </div>
                    </div>

                    <!-- Volume Ducking Info -->
                    <div class="p-4 rounded-2xl bg-md-surface-container-highest/30 border border-md-outline-variant/20 flex items-start gap-3">
                      <span class="material-symbols-rounded text-md-primary mt-0.5">auto_awesome</span>
                      <div class="text-xs text-md-on-surface-variant leading-relaxed">
                        <strong class="text-md-on-surface">Công nghệ giảm âm lượng thông minh (Audio Ducking):</strong>
                        Khi có thành viên phát biểu hoặc nói trong kênh thoại, âm lượng phim sẽ tự động giảm xuống 20% và êm ái tăng trở lại khi dứt lời.
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            </template>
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

              <div class="flex items-center gap-2">
                <button
                  type="button"
                  class="px-6 py-2.5 rounded-full bg-md-primary text-md-on-primary font-bold text-label-large hover:bg-md-primary/90 active:scale-95 transition-all shadow-md"
                  @click="$emit('update:modelValue', false)"
                >
                  {{ isHost ? 'Thu nhỏ & Chọn phim' : 'Đóng sảnh chờ' }}
                </button>
              </div>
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
import { ref, computed, onMounted, watch, nextTick } from 'vue'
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
const shareTab = ref<'wifi' | 'tailscale' | 'internet'>('internet')

// Left Rail Navigation & Dedicated Party Tabs
const activePartyTab = ref<'overview' | 'chat' | 'voice'>('overview')
const lobbyInputMsg = ref('')
const isLocalMuted = ref(false)
const isLocalDeafened = ref(false)
const chatContainer = ref<HTMLDivElement | null>(null)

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

const speakingMembers = computed(() => {
  return members.value.filter(
    (m) => m.speaking || partyState.speakingPeers.has(m.peerId)
  )
})

const inviteRoomId = computed(() => {
  if (props.initialPartyId) return props.initialPartyId
  if (typeof window !== 'undefined') {
    const params = new URLSearchParams(window.location.search)
    return params.get('party') || ''
  }
  return ''
})

const isHostMode = computed(() => {
  return activeEntryTab.value === 'create'
})

const targetRoomId = computed(() => {
  return inviteRoomId.value || joinRoomCode.value.trim()
})

const canUseInternetTunnel = computed(() => {
  // Only host on desktop can spin up a new Cloudflare tunnel
  if (!isHost.value) return false
  if (!systemCtx.value) return true
  return systemCtx.value.isDesktop !== false
})

const activeTunnelUrl = computed(() => {
  // 1. Host local state
  if (tunnelUrl.value) return tunnelUrl.value
  // 2. Room tunnelUrl from backend / WebSocket
  if (currentRoom.value?.tunnelUrl) return currentRoom.value.tunnelUrl
  // 3. Current active web session if running under Cloudflare / HTTPS domain
  if (typeof window !== 'undefined') {
    const loc = window.location
    if (
      loc.hostname.includes('trycloudflare.com') ||
      loc.hostname.includes('cloudflare') ||
      (loc.protocol === 'https:' && !loc.hostname.includes('localhost') && !loc.hostname.includes('127.0.0.1'))
    ) {
      return loc.origin
    }
  }
  return null
})

const displayLanLinks = computed(() => {
  if (roomInfo.value) {
    return [roomInfo.value.localLink, ...(roomInfo.value.lanLinks ?? [])]
  }
  if (typeof window !== 'undefined' && currentRoom.value) {
    return [`${window.location.origin}/?party=${currentRoom.value.id}`]
  }
  return []
})

const tailscaleInfo = computed(() => systemCtx.value?.tailscale)

const tailscaleLink = computed(() => {
  const roomId = currentRoom.value?.id || roomInfo.value?.roomId
  if (!roomId) return null
  if (roomInfo.value?.tailscaleLink) return roomInfo.value.tailscaleLink
  if (tailscaleInfo.value?.active && tailscaleInfo.value.ip) {
    const port = typeof window !== 'undefined' ? window.location.port || '3000' : '3000'
    return `http://${tailscaleInfo.value.ip}:${port}/?party=${roomId}`
  }
  return null
})

const tailscaleMagicDnsLink = computed(() => {
  const roomId = currentRoom.value?.id || roomInfo.value?.roomId
  if (!roomId) return null
  if (tailscaleInfo.value?.active && tailscaleInfo.value.magicDns) {
    const port = typeof window !== 'undefined' ? window.location.port || '3000' : '3000'
    return `http://${tailscaleInfo.value.magicDns}:${port}/?party=${roomId}`
  }
  return null
})

const tailscaleQrUrl = computed(() => {
  const link = tailscaleMagicDnsLink.value || tailscaleLink.value
  return link
    ? `https://api.qrserver.com/v1/create-qr-code/?size=180x180&data=${encodeURIComponent(link)}`
    : ''
})

const primaryShareLink = computed(() =>
  tunnelLink.value ||
  tailscaleMagicDnsLink.value ||
  tailscaleLink.value ||
  displayLanLinks.value[1] ||
  displayLanLinks.value[0] ||
  ''
)

const qrUrl = computed(() => {
  const link = displayLanLinks.value[1] || displayLanLinks.value[0] || ''
  if (!link || qrError.value) return ''
  return `https://api.qrserver.com/v1/create-qr-code/?size=180x180&data=${encodeURIComponent(link)}`
})

const tunnelLink = computed(() => {
  const roomId = currentRoom.value?.id || roomInfo.value?.roomId
  if (activeTunnelUrl.value && roomId) {
    return `${activeTunnelUrl.value}/?party=${roomId}`
  }
  return null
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

watch(
  () => partyState.chatMessages.length,
  async () => {
    if (activePartyTab.value === 'chat') {
      await nextTick()
      if (chatContainer.value) {
        chatContainer.value.scrollTop = chatContainer.value.scrollHeight
      }
    }
  }
)

watch(activePartyTab, async (newTab) => {
  if (newTab === 'chat') {
    await nextTick()
    if (chatContainer.value) {
      chatContainer.value.scrollTop = chatContainer.value.scrollHeight
    }
  }
})

onMounted(() => {
  fetchSystemContext()
})

async function handleEntrySubmit() {
  const cleanNick = nickname.value.trim()
  if (!cleanNick || cleanNick.length < 2 || isSubmitting.value) return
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
      let roomId = targetRoomId.value.trim()
      if (/^https?:\/\//i.test(roomId)) {
        try {
          const parsed = new URL(roomId)
          const p = parsed.searchParams.get('party')
          if (p) {
            roomId = p
            const desktopApi = (window as any).desktopApi
            if (desktopApi && typeof desktopApi.navigate === 'function') {
              desktopApi.navigate(targetRoomId.value.trim())
              return
            }
          }
        } catch {
          /* ignore */
        }
      }
      roomId = roomId.toUpperCase()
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

function leaveVoiceChat() {
  voiceEngine.destroy()
  isLocalMuted.value = false
  isLocalDeafened.value = false
}

function sendLobbyMessage() {
  const text = lobbyInputMsg.value.trim()
  if (!text) return
  partyClient.sendChat(text, 0)
  lobbyInputMsg.value = ''
}

function formatMsgTime(ts?: number): string {
  if (!ts) return ''
  const d = new Date(ts)
  return `${d.getHours().toString().padStart(2, '0')}:${d.getMinutes().toString().padStart(2, '0')}`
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
