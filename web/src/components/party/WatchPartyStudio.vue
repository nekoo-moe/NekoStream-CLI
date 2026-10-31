<template>
  <div class="w-full max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 py-6 space-y-6">
    <!-- Top Header Bar -->
    <div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4 bg-md-surface-container-low/70 backdrop-blur-xl border border-md-outline-variant/30 rounded-3xl p-5 shadow-elevation-1">
      <div class="flex items-center gap-3.5">
        <div class="w-12 h-12 rounded-2xl bg-md-primary/15 text-md-primary flex items-center justify-center shrink-0 shadow-sm">
          <span class="material-symbols-rounded text-3xl">groups</span>
        </div>
        <div>
          <div class="flex items-center gap-2">
            <h1 class="text-title-large font-bold text-md-on-surface">
              {{ isInParty ? 'Sảnh xem chung (Watch Party)' : 'Xem chung cùng bạn bè' }}
            </h1>
            <span
              v-if="isInParty"
              class="px-2.5 py-0.5 rounded-full text-xs font-bold font-mono tracking-wider"
              :class="isHost ? 'bg-md-primary/20 text-md-primary' : 'bg-md-secondary-container text-md-on-secondary-container'"
            >
              {{ isHost ? 'CHỦ PHÒNG' : 'KHÁCH' }}
            </span>
          </div>
          <p class="text-xs text-md-on-surface-variant font-medium">
            {{ isInParty
              ? `Phòng ${currentRoom?.id} • ${members.length} người đang tham gia • Voice Chat P2P & Đồng bộ 100%`
              : 'Thưởng thức anime cùng bạn bè qua liên kết Cloudflare siêu tốc, không cần mở cổng mạng' }}
          </p>
        </div>
      </div>

      <!-- Quick Room Code & Actions if in party -->
      <div v-if="isInParty" class="flex items-center gap-2 w-full sm:w-auto justify-end">
        <button
          type="button"
          class="flex items-center gap-1.5 px-4 py-2 rounded-full font-bold text-xs transition-all cursor-pointer"
          :class="copied === 'primary_link' ? 'bg-md-tertiary-container text-md-on-tertiary-container' : 'bg-md-primary text-md-on-primary hover:bg-md-primary/90 shadow-sm'"
          @click="copyText(primaryShareLink, 'primary_link')"
        >
          <span class="material-symbols-rounded text-base">{{ copied === 'primary_link' ? 'check' : 'link' }}</span>
          {{ copied === 'primary_link' ? 'Đã chép link!' : 'Sao chép link mời' }}
        </button>

        <button
          type="button"
          class="flex items-center gap-1.5 px-3.5 py-2 rounded-full font-bold text-xs bg-md-surface-container-high hover:bg-md-error/15 text-md-error transition-all cursor-pointer"
          @click="leaveParty"
        >
          <span class="material-symbols-rounded text-base">logout</span>
          Rời phòng
        </button>
      </div>
    </div>

    <!-- ───────────────────────────────────────────────────────────── -->
    <!-- CASE 1: NOT IN PARTY (Create or Join)                        -->
    <!-- ───────────────────────────────────────────────────────────── -->
    <div v-if="!isInParty" class="grid grid-cols-1 lg:grid-cols-2 gap-6">
      <!-- Card A: Create Room -->
      <div class="bg-md-surface-container-low/70 backdrop-blur-xl rounded-3xl p-6 sm:p-8 border border-md-outline-variant/30 shadow-elevation-1 flex flex-col justify-between space-y-6">
        <div class="space-y-4">
          <div class="w-12 h-12 rounded-2xl bg-md-primary/15 text-md-primary flex items-center justify-center">
            <span class="material-symbols-rounded text-3xl">add_to_queue</span>
          </div>
          <div>
            <h2 class="text-title-large font-bold text-md-on-surface">Tạo phòng xem chung mới</h2>
            <p class="text-xs text-md-on-surface-variant mt-1 leading-relaxed">
              Bạn sẽ là chủ phòng (Host). Bạn có quyền chọn phim, tua thời gian, tạo link kết nối Cloudflare toàn cầu để bạn bè ở xa cùng tham gia.
            </p>
          </div>

          <div class="space-y-2 pt-2">
            <label class="text-label-medium font-bold text-md-on-surface-variant block">Tên hiển thị của bạn</label>
            <input
              v-model="hostNickname"
              type="text"
              maxlength="20"
              placeholder="Nhập tên hiển thị (ví dụ: Neko, heiznerd...)"
              class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-medium text-md-on-surface outline-none border border-md-outline-variant/40 focus:border-md-primary transition-colors"
              @keydown.enter="handleCreateRoom"
            />
          </div>
        </div>

        <button
          type="button"
          :disabled="hostNickname.trim().length < 2 || isSubmitting"
          class="w-full py-3.5 px-6 rounded-full bg-md-primary text-md-on-primary font-bold text-label-large hover:bg-md-primary/90 active:scale-[.98] transition-all shadow-md shadow-md-primary/20 flex items-center justify-center gap-2 cursor-pointer disabled:opacity-40"
          @click="handleCreateRoom"
        >
          <span class="material-symbols-rounded text-xl">{{ isSubmitting ? 'sync' : 'add' }}</span>
          {{ isSubmitting ? 'Đang tạo phòng...' : 'Tạo phòng xem chung' }}
        </button>
      </div>

      <!-- Card B: Join Room -->
      <div class="bg-md-surface-container-low/70 backdrop-blur-xl rounded-3xl p-6 sm:p-8 border border-md-outline-variant/30 shadow-elevation-1 flex flex-col justify-between space-y-6">
        <div class="space-y-4">
          <div class="w-12 h-12 rounded-2xl bg-md-tertiary/15 text-md-tertiary flex items-center justify-center">
            <span class="material-symbols-rounded text-3xl">login</span>
          </div>
          <div>
            <h2 class="text-title-large font-bold text-md-on-surface">Vào bằng mã phòng hoặc link Cloudflare</h2>
            <p class="text-xs text-md-on-surface-variant mt-1 leading-relaxed">
              Nhập mã phòng 6 chữ số (ví dụ: <code class="font-mono font-bold text-md-primary">NEKO-87UBKT</code>) hoặc dán toàn bộ đường link do chủ phòng chia sẻ.
            </p>
          </div>

          <div class="space-y-3 pt-2">
            <div>
              <label class="text-label-medium font-bold text-md-on-surface-variant block mb-1">Mã phòng hoặc Link chia sẻ</label>
              <input
                v-model="joinInput"
                type="text"
                placeholder="Dán mã phòng (NEKO-...) hoặc link https://*.trycloudflare.com"
                class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-medium font-mono text-md-on-surface outline-none border border-md-outline-variant/40 focus:border-md-primary transition-colors"
                @keydown.enter="handleJoinRoom"
              />
            </div>

            <div>
              <label class="text-label-medium font-bold text-md-on-surface-variant block mb-1">Tên hiển thị của bạn</label>
              <input
                v-model="guestNickname"
                type="text"
                maxlength="20"
                placeholder="Nhập tên hiển thị..."
                class="w-full bg-md-surface-container rounded-2xl px-4 py-3 text-body-medium text-md-on-surface outline-none border border-md-outline-variant/40 focus:border-md-primary transition-colors"
                @keydown.enter="handleJoinRoom"
              />
            </div>
          </div>
        </div>

        <button
          type="button"
          :disabled="!joinInput.trim() || guestNickname.trim().length < 2 || isSubmitting"
          class="w-full py-3.5 px-6 rounded-full bg-md-tertiary-container text-md-on-tertiary-container font-bold text-label-large hover:brightness-110 active:scale-[.98] transition-all shadow-md flex items-center justify-center gap-2 cursor-pointer disabled:opacity-40"
          @click="handleJoinRoom"
        >
          <span class="material-symbols-rounded text-xl">login</span>
          {{ isSubmitting ? 'Đang kết nối...' : 'Tham gia phòng' }}
        </button>
      </div>
    </div>

    <!-- ───────────────────────────────────────────────────────────── -->
    <!-- CASE 2: IN PARTY STUDIO (Two-Column Workspace)               -->
    <!-- ───────────────────────────────────────────────────────────── -->
    <div v-else class="grid grid-cols-1 lg:grid-cols-12 gap-6 min-h-[620px]">
      <!-- Left Column: Voice & Chat Station (5 Cols) -->
      <div class="lg:col-span-5 flex flex-col gap-6">
        <!-- Voice P2P Station -->
        <div class="bg-md-surface-container-low/80 backdrop-blur-xl rounded-3xl p-5 border border-md-outline-variant/30 shadow-elevation-1 space-y-4">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2.5">
              <span class="material-symbols-rounded text-md-primary">mic</span>
              <h3 class="text-title-medium font-bold text-md-on-surface">Voice Chat P2P</h3>
            </div>
            <div class="flex items-center gap-1.5 text-xs font-bold">
              <span
                class="w-2.5 h-2.5 rounded-full"
                :class="partyState.isVoiceConnected ? 'bg-md-tertiary animate-pulse' : 'bg-md-on-surface-variant/40'"
              />
              <span class="text-md-on-surface-variant">
                {{ partyState.isVoiceConnected ? 'Đã kết nối thoại' : 'Chưa bật thoại' }}
              </span>
            </div>
          </div>

          <!-- Voice Quick Controls -->
          <div class="grid grid-cols-2 gap-2 pt-1">
            <button
              v-if="!partyState.isVoiceConnected"
              type="button"
              class="col-span-2 py-2.5 rounded-2xl bg-md-primary text-md-on-primary font-bold text-xs flex items-center justify-center gap-2 hover:bg-md-primary/90 transition-all cursor-pointer shadow-sm"
              @click="joinVoice"
            >
              <span class="material-symbols-rounded text-base">mic</span>
              Bật Voice Chat ngay
            </button>

            <template v-else>
              <button
                type="button"
                class="py-2.5 rounded-2xl font-bold text-xs flex items-center justify-center gap-1.5 transition-all cursor-pointer"
                :class="isLocalMuted ? 'bg-md-error/20 text-md-error' : 'bg-md-primary/15 text-md-primary hover:bg-md-primary/25'"
                @click="toggleMic"
              >
                <span class="material-symbols-rounded text-base">{{ isLocalMuted ? 'mic_off' : 'mic' }}</span>
                {{ isLocalMuted ? 'Bật Micro' : 'Tắt Micro' }}
              </button>

              <button
                type="button"
                class="py-2.5 rounded-2xl font-bold text-xs bg-md-surface-container-highest hover:bg-md-error/15 text-md-error transition-all flex items-center justify-center gap-1.5 cursor-pointer"
                @click="leaveVoice"
              >
                <span class="material-symbols-rounded text-base">call_end</span>
                Tắt đàm thoại
              </button>
            </template>
          </div>

          <!-- Members Voice List -->
          <div class="space-y-2 pt-1">
            <div class="text-[11px] font-bold text-md-on-surface-variant uppercase tracking-wider">
              Thành viên trong phòng ({{ members.length }})
            </div>
            <div class="space-y-1.5 max-h-48 overflow-y-auto touch-scroll pr-1">
              <div
                v-for="m in members"
                :key="m.peerId"
                class="flex items-center justify-between p-2.5 rounded-2xl bg-md-surface-container-high/60 border border-md-outline-variant/20 text-xs"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <div
                    class="w-7 h-7 rounded-full flex items-center justify-center font-bold text-xs shrink-0"
                    :class="[
                      m.isHost ? 'bg-md-primary text-md-on-primary' : 'bg-md-secondary-container text-md-on-secondary-container',
                      (m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'ring-2 ring-md-tertiary animate-pulse' : ''
                    ]"
                  >
                    {{ m.nickname.charAt(0).toUpperCase() }}
                  </div>
                  <div class="truncate">
                    <span class="font-semibold text-md-on-surface">{{ m.nickname }}</span>
                    <span v-if="m.isHost" class="ml-1 text-[9px] font-bold text-md-primary">HOST</span>
                    <span v-if="m.peerId === partyState.selfMember?.peerId" class="ml-1 text-[9px] text-md-on-surface-variant">BẠN</span>
                  </div>
                </div>

                <div class="flex items-center gap-1">
                  <span
                    class="material-symbols-rounded text-sm"
                    :class="m.micMuted ? 'text-md-error' : ((m.speaking || partyState.speakingPeers.has(m.peerId)) ? 'text-md-tertiary animate-pulse' : 'text-md-on-surface-variant')"
                  >
                    {{ m.micMuted ? 'mic_off' : 'mic' }}
                  </span>
                  <button
                    v-if="isHost && !m.isHost"
                    type="button"
                    class="w-6 h-6 rounded-full flex items-center justify-center text-md-error hover:bg-md-error/15 cursor-pointer ml-1"
                    title="Đá khỏi phòng"
                    @click="kickMember(m.peerId)"
                  >
                    <span class="material-symbols-rounded text-xs">person_remove</span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>

        <!-- Live Room Chat -->
        <div class="bg-md-surface-container-low/80 backdrop-blur-xl rounded-3xl border border-md-outline-variant/30 shadow-elevation-1 flex flex-col flex-1 min-h-[350px] overflow-hidden">
          <div class="px-5 py-3.5 border-b border-md-outline-variant/30 bg-md-surface-container/60 flex items-center justify-between shrink-0">
            <div class="flex items-center gap-2">
              <span class="material-symbols-rounded text-md-primary">forum</span>
              <h3 class="text-title-medium font-bold text-md-on-surface">Trò chuyện</h3>
            </div>
            <span class="text-xs text-md-on-surface-variant font-medium">
              {{ partyState.chatMessages.length }} tin nhắn
            </span>
          </div>

          <!-- Message stream -->
          <div ref="chatBox" class="flex-1 overflow-y-auto p-4 space-y-3 touch-scroll">
            <div
              v-if="partyState.chatMessages.length === 0"
              class="h-full flex flex-col items-center justify-center text-center text-md-on-surface-variant/60 py-8 space-y-2"
            >
              <span class="material-symbols-rounded text-3xl opacity-40">chat</span>
              <p class="text-xs font-semibold">Chưa có tin nhắn trong phòng</p>
              <p class="text-[11px]">Gửi lời chào hoặc bàn luận về anime!</p>
            </div>

            <div
              v-for="(msg, i) in partyState.chatMessages"
              :key="i"
              class="flex flex-col"
              :class="msg.isSelf ? 'items-end' : 'items-start'"
            >
              <div class="flex items-center gap-1.5 mb-1 px-1">
                <span class="text-[11px] font-bold text-md-on-surface-variant">{{ msg.nickname }}</span>
                <span class="text-[10px] text-md-on-surface-variant/60 font-mono">{{ formatTime(msg.timestamp) }}</span>
              </div>
              <div
                class="max-w-[85%] rounded-2xl px-3.5 py-2 text-xs break-words leading-relaxed"
                :class="msg.isSelf ? 'bg-md-primary text-md-on-primary rounded-br-xs' : 'bg-md-surface-container-highest text-md-on-surface rounded-bl-xs'"
              >
                {{ msg.text }}
              </div>
            </div>
          </div>

          <!-- Input bar -->
          <form class="p-3 border-t border-md-outline-variant/30 bg-md-surface-container/60 flex items-center gap-2" @submit.prevent="sendChat">
            <input
              v-model="inputMsg"
              type="text"
              maxlength="200"
              placeholder="Nhập tin nhắn trò chuyện..."
              class="flex-1 bg-md-surface-container-highest text-md-on-surface rounded-full px-4 py-2.5 text-xs outline-none border border-transparent focus:border-md-primary transition-colors"
            />
            <button
              type="submit"
              :disabled="!inputMsg.trim()"
              class="w-9 h-9 rounded-full bg-md-primary text-md-on-primary flex items-center justify-center disabled:opacity-40 hover:bg-md-primary/90 transition-all cursor-pointer shrink-0"
            >
              <span class="material-symbols-rounded text-base">send</span>
            </button>
          </form>
        </div>
      </div>

      <!-- Right Column: Media Playback & Cloudflare Share Hub (7 Cols) -->
      <div class="lg:col-span-7 flex flex-col gap-6">
        <!-- Media Playback Box -->
        <div class="bg-md-surface-container-low/80 backdrop-blur-xl rounded-3xl p-6 border border-md-outline-variant/30 shadow-elevation-1 space-y-4">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2.5">
              <span class="material-symbols-rounded text-md-primary">movie</span>
              <h3 class="text-title-medium font-bold text-md-on-surface">Trạng thái phát phim</h3>
            </div>
            <span
              class="px-2.5 py-0.5 rounded-full text-xs font-bold"
              :class="hasActivePlayback ? 'bg-md-primary/20 text-md-primary' : 'bg-md-surface-container-highest text-md-on-surface-variant'"
            >
              {{ hasActivePlayback ? 'ĐANG PHÁT' : 'CHỜ CHỌN PHIM' }}
            </span>
          </div>

          <!-- If active media -->
          <div v-if="hasActivePlayback" class="bg-md-surface-container rounded-2xl p-4 border border-md-outline-variant/30 flex flex-col sm:flex-row items-center justify-between gap-4">
            <div class="space-y-1 text-center sm:text-left">
              <p class="text-xs text-md-on-surface-variant font-medium">Phim đang xem chung cùng phòng:</p>
              <h4 class="text-body-large font-bold text-md-primary">{{ currentPlayingTitle || 'Anime đã chọn' }}</h4>
            </div>

            <button
              type="button"
              class="w-full sm:w-auto px-6 py-3 rounded-full bg-md-primary text-md-on-primary font-bold text-xs hover:bg-md-primary/90 transition-all shadow-md flex items-center justify-center gap-2 cursor-pointer"
              @click="$emit('openPlayer')"
            >
              <span class="material-symbols-rounded text-base">play_arrow</span>
              Vào xem phim cùng phòng
            </button>
          </div>

          <!-- If in lobby without movie -->
          <div v-else class="text-center py-6 px-4 bg-md-surface-container rounded-2xl border border-md-outline-variant/30 space-y-2">
            <span class="material-symbols-rounded text-3xl text-md-on-surface-variant/60">schedule</span>
            <p class="text-xs text-md-on-surface font-semibold">
              {{ isHost ? 'Bạn đang ở sảnh chờ. Hãy chọn một bộ anime từ mục Khám phá để cả phòng cùng xem!' : 'Chủ phòng đang chọn phim. Bạn chỉ cần ngồi chờ, phim sẽ tự động phát!' }}
            </p>
            <p class="text-[11px] text-md-on-surface-variant">
              Tất cả các thành viên trong phòng sẽ tự động chuyển tập và đồng bộ chính xác từng giây.
            </p>
          </div>
        </div>

        <!-- Connection & Share Hub (Cloudflare Front-and-Center!) -->
        <div class="bg-md-surface-container-low/80 backdrop-blur-xl rounded-3xl p-6 border border-md-outline-variant/30 shadow-elevation-1 space-y-4 flex-1">
          <div class="flex items-center justify-between">
            <div class="flex items-center gap-2.5">
              <span class="material-symbols-rounded text-md-primary">share</span>
              <h3 class="text-title-medium font-bold text-md-on-surface">Chia sẻ liên kết sảnh</h3>
            </div>

            <!-- Share Tabs -->
            <div class="flex gap-1 p-0.5 bg-md-surface-container rounded-full text-xs font-bold">
              <button
                type="button"
                class="px-3 py-1 rounded-full transition-colors cursor-pointer"
                :class="shareTab === 'cloudflare' ? 'bg-md-primary text-md-on-primary' : 'text-md-on-surface-variant hover:text-md-on-surface'"
                @click="shareTab = 'cloudflare'"
              >
                Cloudflare (Toàn cầu)
              </button>
              <button
                type="button"
                class="px-3 py-1 rounded-full transition-colors cursor-pointer"
                :class="shareTab === 'tailscale' ? 'bg-md-primary text-md-on-primary' : 'text-md-on-surface-variant hover:text-md-on-surface'"
                @click="shareTab = 'tailscale'"
              >
                Tailscale
              </button>
              <button
                type="button"
                class="px-3 py-1 rounded-full transition-colors cursor-pointer"
                :class="shareTab === 'wifi' ? 'bg-md-primary text-md-on-primary' : 'text-md-on-surface-variant hover:text-md-on-surface'"
                @click="shareTab = 'wifi'"
              >
                Cùng Wi-Fi
              </button>
            </div>
          </div>

          <!-- TAB 1: Cloudflare Tunnel (Default & Recommended) -->
          <div v-if="shareTab === 'cloudflare'" class="space-y-4 pt-1">
            <template v-if="activeTunnelUrl">
              <div class="flex flex-col sm:flex-row items-center gap-5 bg-md-surface-container rounded-2xl p-5 border border-md-primary/30">
                <div class="bg-white p-2.5 rounded-2xl shadow shrink-0">
                  <img :src="tunnelQrUrl" alt="Cloudflare QR" width="130" height="130" class="rounded block" />
                </div>
                <div class="space-y-3 flex-1 min-w-0 text-center sm:text-left">
                  <div class="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[10px] font-bold bg-mint/15 text-mint">
                    <span class="w-1.5 h-1.5 rounded-full bg-mint animate-pulse" />
                    Đã kích hoạt Cloudflare Quick Tunnel
                  </div>
                  <div>
                    <p class="text-xs text-md-on-surface-variant">Đường link toàn cầu (bạn bè mở bất cứ đâu đều xem được):</p>
                    <p class="text-xs font-mono font-bold text-md-primary truncate mt-0.5">{{ tunnelLink }}</p>
                  </div>
                  <button
                    type="button"
                    class="py-2 px-4 rounded-full bg-md-primary text-md-on-primary font-bold text-xs hover:bg-md-primary/90 transition-all flex items-center justify-center gap-1.5 cursor-pointer shadow-sm w-full sm:w-auto"
                    @click="copyText(tunnelLink!, 'cf_link')"
                  >
                    <span class="material-symbols-rounded text-sm">{{ copied === 'cf_link' ? 'check' : 'content_copy' }}</span>
                    {{ copied === 'cf_link' ? 'Đã sao chép link!' : 'Sao chép link Cloudflare' }}
                  </button>
                </div>
              </div>
              <p class="text-[11px] text-md-on-surface-variant">
                * Không cần mở cổng router (Port Forwarding), hoạt động qua mọi mạng NAT/4G/5G với giao thức HTTPS bảo mật.
              </p>
            </template>

            <template v-else-if="isHost">
              <div class="text-center py-8 px-6 bg-md-surface-container rounded-2xl border border-md-outline-variant/30 space-y-4">
                <div class="w-12 h-12 mx-auto rounded-2xl bg-md-tertiary/15 text-md-tertiary flex items-center justify-center">
                  <span class="material-symbols-rounded text-3xl">cloud</span>
                </div>
                <div class="space-y-1">
                  <h4 class="text-body-large font-bold text-md-on-surface">Kích hoạt kết nối Internet toàn cầu Cloudflare</h4>
                  <p class="text-xs text-md-on-surface-variant max-w-md mx-auto leading-relaxed">
                    Tạo đường link HTTPS tạm thời miễn phí (trycloudflare.com) trong 1 cú nhấp để bạn bè ở xa có thể xem chung ngay lập tức.
                  </p>
                </div>
                <button
                  type="button"
                  :disabled="isStartingTunnel"
                  class="py-3 px-6 rounded-full bg-md-primary text-md-on-primary font-bold text-xs hover:bg-md-primary/90 transition-all cursor-pointer shadow-md inline-flex items-center gap-2 disabled:opacity-50"
                  @click="startCloudflareTunnel"
                >
                  <span class="material-symbols-rounded text-base">{{ isStartingTunnel ? 'sync' : 'bolt' }}</span>
                  {{ isStartingTunnel ? 'Đang khởi động Cloudflare Tunnel...' : 'Bật Link Cloudflare (Toàn cầu)' }}
                </button>
              </div>
            </template>

            <template v-else>
              <div class="text-center py-8 px-6 bg-md-surface-container rounded-2xl border border-md-outline-variant/30 space-y-2">
                <span class="material-symbols-rounded text-3xl text-md-on-surface-variant/50">cloud_off</span>
                <p class="text-xs font-semibold text-md-on-surface">Chủ phòng chưa bật link Internet Cloudflare</p>
                <p class="text-[11px] text-md-on-surface-variant">Hãy nhắc chủ phòng kích hoạt nếu bạn có bạn bè muốn tham gia từ xa.</p>
              </div>
            </template>
          </div>

          <!-- TAB 2: Tailscale -->
          <div v-else-if="shareTab === 'tailscale'" class="space-y-3 pt-1">
            <template v-if="tailscaleLink">
              <div class="flex flex-col sm:flex-row items-center gap-5 bg-md-surface-container rounded-2xl p-5 border border-md-outline-variant/30">
                <div class="bg-white p-2.5 rounded-2xl shadow shrink-0">
                  <img :src="tailscaleQrUrl" alt="Tailscale QR" width="130" height="130" class="rounded block" />
                </div>
                <div class="space-y-2.5 flex-1 min-w-0 text-center sm:text-left">
                  <span class="px-2.5 py-0.5 rounded-full text-[10px] font-bold bg-md-tertiary/20 text-md-tertiary">
                    Tailnet IP: {{ tailscaleInfo?.ip }}
                  </span>
                  <p class="text-xs font-mono font-bold text-md-on-surface truncate">{{ tailscaleLink }}</p>
                  <button
                    type="button"
                    class="py-2 px-4 rounded-full bg-md-surface-container-highest hover:bg-md-primary/15 text-md-primary font-bold text-xs transition-all inline-flex items-center gap-1.5 cursor-pointer"
                    @click="copyText(tailscaleLink!, 'ts_link')"
                  >
                    <span class="material-symbols-rounded text-sm">{{ copied === 'ts_link' ? 'check' : 'content_copy' }}</span>
                    {{ copied === 'ts_link' ? 'Đã sao chép' : 'Sao chép link Tailscale' }}
                  </button>
                </div>
              </div>
            </template>
            <template v-else>
              <div class="text-center py-8 px-4 bg-md-surface-container rounded-2xl border border-md-outline-variant/30 space-y-2">
                <span class="material-symbols-rounded text-3xl text-md-on-surface-variant/50">hub</span>
                <p class="text-xs font-bold text-md-on-surface">Chưa phát hiện Tailscale trên máy</p>
                <p class="text-[11px] text-md-on-surface-variant max-w-sm mx-auto">
                  Nếu bạn và bạn bè cùng dùng mạng riêng ảo Tailscale, hãy bật ứng dụng Tailscale để xem chung độ trễ thấp nhất.
                </p>
              </div>
            </template>
          </div>

          <!-- TAB 3: Wi-Fi LAN -->
          <div v-else class="space-y-3 pt-1">
            <div class="flex flex-col sm:flex-row items-center gap-5 bg-md-surface-container rounded-2xl p-5 border border-md-outline-variant/30">
              <div class="bg-white p-2.5 rounded-2xl shadow shrink-0">
                <img :src="wifiQrUrl" alt="Wi-Fi QR" width="130" height="130" class="rounded block" />
              </div>
              <div class="space-y-2 flex-1 min-w-0 text-center sm:text-left">
                <p class="text-xs text-md-on-surface-variant font-medium">Link cho các thiết bị cùng kết nối Wi-Fi:</p>
                <div
                  v-for="(link, i) in displayLanLinks.slice(0, 2)"
                  :key="link"
                  class="flex items-center justify-between bg-md-surface-container-highest/60 rounded-xl px-3 py-1.5 text-xs font-mono border border-md-outline-variant/20"
                >
                  <span class="truncate mr-2">{{ link }}</span>
                  <button
                    type="button"
                    class="shrink-0 text-md-primary font-bold hover:underline cursor-pointer"
                    @click="copyText(link, 'lan_' + i)"
                  >
                    {{ copied === 'lan_' + i ? 'Đã chép' : 'Chép' }}
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, watch, nextTick } from 'vue'
import { partyClient, partyState } from '../../lib/party-client'
import { voiceEngine } from '../../lib/webrtc-voice'
import { API_BASE } from '../../lib/api'
import type { PartyMember } from '../../types/party'

const props = defineProps<{
  currentPlayingTitle?: string
}>()

const emit = defineEmits<{
  (e: 'openPlayer'): void
  (e: 'partyJoined'): void
}>()

// State
const hostNickname = ref('Host')
const guestNickname = ref('Khách')
const joinInput = ref('')
const isSubmitting = ref(false)
const shareTab = ref<'cloudflare' | 'tailscale' | 'wifi'>('cloudflare')
const copied = ref<string | null>(null)
const inputMsg = ref('')
const chatBox = ref<HTMLDivElement | null>(null)
const isStartingTunnel = ref(false)
const localTunnelUrl = ref<string | null>(null)
const lanLinks = ref<string[]>([])
const tailscaleInfo = ref<{ active: boolean; ip: string | null } | null>(null)

// Computed
const isInParty = computed(() => partyState.isConnected && !!partyState.room)
const currentRoom = computed(() => partyState.room)
const members = computed<PartyMember[]>(() => partyState.members)
const isHost = computed(() => partyState.selfMember?.isHost ?? false)
const isLocalMuted = computed(() => partyState.isMuted)
const hasActivePlayback = computed(() => Boolean(partyState.room?.playback?.animeId))

const activeTunnelUrl = computed(() => {
  return localTunnelUrl.value || currentRoom.value?.tunnelUrl || null
})

const tunnelLink = computed(() => {
  if (!activeTunnelUrl.value || !currentRoom.value?.id) return null
  return `${activeTunnelUrl.value}/?party=${currentRoom.value.id}`
})

const tailscaleLink = computed(() => {
  if (!tailscaleInfo.value?.ip || !currentRoom.value?.id) return null
  return `http://${tailscaleInfo.value.ip}:3000/?party=${currentRoom.value.id}`
})

const displayLanLinks = computed(() => {
  if (!currentRoom.value?.id) return []
  return lanLinks.value.map((l) => (l.includes('?') ? l : `${l}/?party=${currentRoom.value?.id}`))
})

const primaryShareLink = computed(() => {
  if (tunnelLink.value) return tunnelLink.value
  if (tailscaleLink.value) return tailscaleLink.value
  if (displayLanLinks.value.length > 0) return displayLanLinks.value[0]
  if (typeof window !== 'undefined' && currentRoom.value?.id) {
    return `${window.location.origin}/?party=${currentRoom.value.id}`
  }
  return ''
})

const tunnelQrUrl = computed(() => {
  if (!tunnelLink.value) return ''
  return `https://api.qrserver.com/v1/create-qr-code/?size=150x150&data=${encodeURIComponent(tunnelLink.value)}`
})

const tailscaleQrUrl = computed(() => {
  if (!tailscaleLink.value) return ''
  return `https://api.qrserver.com/v1/create-qr-code/?size=150x150&data=${encodeURIComponent(tailscaleLink.value)}`
})

const wifiQrUrl = computed(() => {
  const l = displayLanLinks.value[0] || primaryShareLink.value
  if (!l) return ''
  return `https://api.qrserver.com/v1/create-qr-code/?size=150x150&data=${encodeURIComponent(l)}`
})

// Methods
async function handleCreateRoom() {
  if (isSubmitting.value) return
  isSubmitting.value = true
  try {
    const res = await fetch(`${API_BASE}/party/create`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ nickname: hostNickname.value.trim() }),
    })
    const data = await res.json()
    if (data.roomId) {
      if (data.lanLinks) lanLinks.value = data.lanLinks
      if (data.tunnelLink && data.tunnelLink.includes('trycloudflare')) {
        localTunnelUrl.value = data.tunnelLink.split('/?party=')[0]
      }
      partyClient.connect(data.roomId, hostNickname.value.trim(), data.hostPeerId)
      emit('partyJoined')
      // Auto check / start cloudflare tunnel on desktop if not yet running
      if (!data.tunnelRunning) {
        startCloudflareTunnel()
      }
    }
  } catch (err) {
    console.error('Lỗi tạo phòng:', err)
  } finally {
    isSubmitting.value = false
  }
}

async function handleJoinRoom() {
  if (isSubmitting.value) return
  const input = joinInput.value.trim()
  if (!input) return
  isSubmitting.value = true

  try {
    // If user pasted a full URL (e.g. https://xxx.trycloudflare.com/?party=NEKO-LUK7KX)
    if (/^https?:\/\//i.test(input)) {
      const parsedUrl = new URL(input)
      const partyCode = parsedUrl.searchParams.get('party') || ''
      if (partyCode) {
        // If Electron desktop API is present, navigate to that remote host directly
        const desktopApi = (window as any).desktopApi
        if (desktopApi && typeof desktopApi.navigate === 'function') {
          desktopApi.navigate(input)
          return
        }
        // Fallback: connect WebSocket directly
        partyClient.connect(partyCode, guestNickname.value.trim())
        emit('partyJoined')
        return
      }
    }

    // Normal room code
    partyClient.connect(input.toUpperCase(), guestNickname.value.trim())
    emit('partyJoined')
  } catch (err) {
    console.error('Lỗi tham gia phòng:', err)
  } finally {
    isSubmitting.value = false
  }
}

async function startCloudflareTunnel() {
  if (isStartingTunnel.value) return
  isStartingTunnel.value = true
  try {
    const res = await fetch(`${API_BASE}/party/tunnel/start`, { method: 'POST' })
    const data = await res.json()
    if (data.ok && data.tunnelUrl) {
      localTunnelUrl.value = data.tunnelUrl
    }
  } catch (err) {
    console.warn('Lỗi bật tunnel:', err)
  } finally {
    isStartingTunnel.value = false
  }
}

function leaveParty() {
  partyClient.disconnect()
  voiceEngine.destroy()
  if (typeof window !== 'undefined') {
    const url = new URL(window.location.href)
    url.searchParams.delete('party')
    window.history.replaceState(null, '', url.pathname)
    sessionStorage.removeItem('neko_guest_mode')
  }
}

async function joinVoice() {
  try {
    await voiceEngine.init(() => {}, () => {})
  } catch (err) {
    console.warn('Lỗi bật voice:', err)
  }
}

function leaveVoice() {
  voiceEngine.destroy()
}

function toggleMic() {
  const current = partyState.isMuted
  voiceEngine.setMute(!current)
  partyClient.sendVoiceState(!current, partyState.isDeafened)
}

function kickMember(peerId: string) {
  partyClient.kickMember(peerId)
}

function sendChat() {
  const t = inputMsg.value.trim()
  if (!t) return
  partyClient.sendChat(t, 0)
  inputMsg.value = ''
  nextTick(() => {
    if (chatBox.value) chatBox.value.scrollTop = chatBox.value.scrollHeight
  })
}

function formatTime(ts?: number): string {
  if (!ts) return ''
  const d = new Date(ts)
  return `${d.getHours().toString().padStart(2, '0')}:${d.getMinutes().toString().padStart(2, '0')}`
}

async function copyText(text: string, key: string) {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text)
    } else {
      const el = document.createElement('textarea')
      el.value = text
      document.body.appendChild(el)
      el.select()
      document.execCommand('copy')
      document.body.removeChild(el)
    }
    copied.value = key
    setTimeout(() => {
      if (copied.value === key) copied.value = null
    }, 2000)
  } catch {
    /* ignore */
  }
}

// Watch chat messages to auto-scroll
watch(
  () => partyState.chatMessages.length,
  () => {
    nextTick(() => {
      if (chatBox.value) chatBox.value.scrollTop = chatBox.value.scrollHeight
    })
  }
)
</script>

