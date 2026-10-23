/** Start the web server for visual preview without opening a system browser. */
import { startWebServer } from '../cli/web-server'

const instance = await startWebServer()
console.log(`SERVER_READY ${instance.url}`)
setInterval(() => {}, 1 << 30)
