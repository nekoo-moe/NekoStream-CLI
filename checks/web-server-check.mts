import assert from 'node:assert/strict'
import { startWebServer, getLocalNetworkIps } from '../cli/web-server'

async function runWebServerCheck() {
  console.log('--- Web Server Check ---')

  const instance = await startWebServer(3888, '127.0.0.1')
  assert(instance.port >= 3888, 'Port should be >= 3888')

  try {
    // 1. Health check
    const healthRes = await fetch(`${instance.url}/api/health`)
    assert.equal(healthRes.status, 200, 'Health endpoint should return 200')
    const healthJson = await healthRes.json()
    assert.equal(healthJson.status, 'ok', 'Health status should be ok')

    // 2. Providers check
    const providersRes = await fetch(`${instance.url}/api/providers`)
    assert.equal(providersRes.status, 200, 'Providers endpoint should return 200')
    const providersJson = await providersRes.json()
    assert(Array.isArray(providersJson.providers), 'Providers should be an array')
    assert(providersJson.providers.some((p: any) => p.id === 'animevietsub'), 'AnimeVietsub should be in providers')
    assert(providersJson.providers.some((p: any) => p.id === 'anime47' && p.isDeprecated), 'Anime47 should be marked deprecated')

    // 3. Frontend HTML check
    const htmlRes = await fetch(`${instance.url}/`)
    assert.equal(htmlRes.status, 200, 'Root should return 200')
    const html = await htmlRes.text()
    assert(html.includes('NekoStream'), 'Root should contain NekoStream')
    assert(html.includes('<div id="app"></div>'), 'Root should contain #app mounting point')

    const assetMatch = html.match(/\/assets\/[^"']+\.js/)
    if (assetMatch) {
      const assetRes = await fetch(`${instance.url}${assetMatch[0]}`)
      assert.equal(assetRes.status, 200, 'Asset JS should return 200')
      assert(assetRes.headers.get('content-type')?.includes('javascript'), 'Asset should have javascript content-type')
    }

    // 4. Local network IPs utility check
    const ips = getLocalNetworkIps()
    assert(Array.isArray(ips), 'getLocalNetworkIps should return an array')
    for (const ip of ips) {
      assert(/^\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}$/.test(ip), `IP should be IPv4: ${ip}`)
      assert(!ip.startsWith('127.'), `IP should not be loopback: ${ip}`)
    }
    console.log('  ok  local network IPs retrieval')

    // 5. Anti-ad stream embed proxy validation check
    const badEmbedRes = await fetch(`${instance.url}/api/embed?url=invalid`)
    assert.equal(badEmbedRes.status, 400, 'Invalid embed url should return 400')
    console.log('  ok  anti-ad stream embed proxy validation')

    console.log('  ok  web server health, providers, and static frontend')
    console.log('\nweb-server-check: all checks passed\n')
  } finally {
    await instance.close()
  }
}

runWebServerCheck().catch((err) => {
  console.error('web-server-check failed:', err)
  process.exit(1)
})

