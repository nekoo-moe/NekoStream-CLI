/** Start the web server for visual preview without opening a system browser.
 * Mirrors `nekostream --web`: Discord presence is owned by this process. */
import { initDiscord } from '../discord'
import { startWebServer } from '../cli/web-server'

initDiscord()
const instance = await startWebServer()
console.log(`SERVER_READY ${instance.url}`)
setInterval(() => {}, 1 << 30)
