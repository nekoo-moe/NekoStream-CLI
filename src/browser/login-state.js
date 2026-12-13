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
  let logout = document.querySelector('a[href*=logout],a[href*=dang-xuat]');
  if (!logout) {
    const form = document.querySelector('form[action$="/dang-xuat"][method=post i]');
    try {
      if (form && new URL(form.action, location.href).origin === location.origin) logout = form;
    } catch {}
  }
  const tvnCabinet = document.querySelector('.logged-in-header-box a.nav-playlist[href],a[href*="/list-cua-ban/f"]');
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
  const loginError = [...document.querySelectorAll('#auth-alert.show.is-error #alert-msg,form.login-form .alert-danger,form.login-form .alert-warning:not(.hidden),.login-form-errors,[data-auth-alert].is-error [data-auth-alert-msg],form[data-auth-form=login] [data-auth-msg].is-error,form[action$="/dang-nhap"] [role=alert]')]
    .find(node => node.textContent.trim() && !node.closest('[hidden],[aria-hidden=true],.hidden'));
  return {
    url: location.href, ready: document.readyState, storage: local, sessionStorage: session,
    accessToken: accessToken || null, userId, userDisplayName,
    loginError: loginError?.textContent?.trim() || null,
    authenticated: !!accessToken || !!(userId && userDisplayName) ||
      !!document.querySelector('a[href*=logout],a[href*=dang-xuat],.upe-handle,.UserInfo,.user-name,.LoggedUser')
  };
})();
