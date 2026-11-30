/* global localStorage, sessionStorage, location, document */
(() => {
  const local = Object.fromEntries(Object.entries(localStorage));
  const session = Object.fromEntries(Object.entries(sessionStorage));
  const storage = {...local, ...session};
  let accessToken = '';
  let user = null;
  const tokenKeys = ['access_token', 'token', 'auth_token', 'authToken', 'jwt', 'bearer'];
  for (const [key, raw] of Object.entries(storage)) {
    let value = raw;
    try { value = JSON.parse(raw); } catch {}
    if (typeof value === 'string' && tokenKeys.includes(key) && /^ey[A-Za-z0-9_-]+\./.test(value)) {
      accessToken = value;
    }
    if (value && typeof value === 'object') {
      const candidate = value.access_token || value.accessToken || value.token;
      if (typeof candidate === 'string' && /^ey[A-Za-z0-9_-]+\./.test(candidate)) accessToken = candidate;
      const candidateUser = value.user || value;
      if (candidateUser.id || candidateUser.user_id) user = candidateUser;
    }
  }
  if (typeof $user !== 'undefined' && Number($user.id) > 0) {
    user = {id: $user.id, name: $user.nickname, avatar: $user.avatar};
  }
  const logout = document.querySelector('a[href*=logout],a[href*=dang-xuat]');
  const tvnCabinet = document.querySelector('.logged-in-header-box a.nav-playlist[href]');
  let tvnUser = null;
  if (logout && tvnCabinet) {
    try {
      const cabinet = new URL(tvnCabinet.href, location.href);
      if (cabinet.origin === location.origin) tvnUser = cabinet.pathname.match(/^\/list-cua-ban\/f(\d+)-([^/]+)\.html$/);
    } catch {}
  }
  const userId = user?.id || user?.user_id || (tvnUser && Number(tvnUser[1])) || null;
  const tvnName = logout && document.querySelector('.nav-user,.user-name,.user-info .name,.nav-member .dropdown-toggle');
  const userDisplayName = user?.username || user?.name || user?.display_name || tvnName?.textContent?.trim() || (tvnUser && decodeURIComponent(tvnUser[2])) || null;
  return {
    url: location.href, ready: document.readyState, storage: local, sessionStorage: session,
    accessToken: accessToken || null, userId, userDisplayName,
    loginError: document.querySelector('#auth-alert.show.is-error #alert-msg,form.login-form .alert-danger,form.login-form .alert-warning:not(.hidden),.login-form-errors')?.textContent || null,
    authenticated: !!accessToken || !!(userId && userDisplayName) ||
      !!document.querySelector('a[href*=logout],a[href*=dang-xuat],.upe-handle,.UserInfo,.user-name,.LoggedUser')
  };
})();
