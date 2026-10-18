import { chromium } from 'playwright'
import fs from 'node:fs'

async function generate() {
  const browser = await chromium.launch({ headless: true })
  const page = await browser.newPage({ viewport: { width: 512, height: 512 } })

  const html = `<!DOCTYPE html>
<html>
<head>
  <style>
    * { margin: 0; padding: 0; box-sizing: border-box; }
    body {
      width: 512px;
      height: 512px;
      background: transparent;
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .squircle {
      width: 480px;
      height: 480px;
      border-radius: 110px;
      background: linear-gradient(135deg, #1b0d24 0%, #2b1130 50%, #15091c 100%);
      border: 6px solid rgba(255, 92, 147, 0.4);
      box-shadow: 0 24px 60px rgba(0, 0, 0, 0.8), 0 0 80px rgba(255, 92, 147, 0.25);
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      position: relative;
      overflow: hidden;
    }
    .glow {
      position: absolute;
      width: 320px;
      height: 320px;
      border-radius: 50%;
      background: radial-gradient(circle, rgba(255, 92, 147, 0.3) 0%, rgba(123, 227, 184, 0.15) 50%, transparent 70%);
      top: 50%;
      left: 50%;
      transform: translate(-50%, -50%);
    }
    .ears {
      position: absolute;
      top: 80px;
      display: flex;
      justify-content: space-between;
      width: 280px;
    }
    .ear-left, .ear-right {
      width: 0;
      height: 0;
      border-left: 36px solid transparent;
      border-right: 36px solid transparent;
      border-bottom: 50px solid #ff5c93;
      filter: drop-shadow(0 0 16px rgba(255, 92, 147, 0.6));
    }
    .ear-left { transform: rotate(-25deg); }
    .ear-right { transform: rotate(25deg); }
    .play-btn {
      position: relative;
      z-index: 2;
      width: 170px;
      height: 170px;
      border-radius: 50%;
      background: linear-gradient(135deg, #ff5c93 0%, #ff85ab 100%);
      box-shadow: 0 12px 36px rgba(255, 92, 147, 0.5), inset 0 2px 8px rgba(255, 255, 255, 0.4);
      display: flex;
      align-items: center;
      justify-content: center;
      margin-top: 25px;
    }
    .play-icon {
      width: 0;
      height: 0;
      border-top: 34px solid transparent;
      border-bottom: 34px solid transparent;
      border-left: 56px solid #14091c;
      margin-left: 12px;
    }
  </style>
</head>
<body>
  <div class="squircle">
    <div class="glow"></div>
    <div class="ears">
      <div class="ear-left"></div>
      <div class="ear-right"></div>
    </div>
    <div class="play-btn">
      <div class="play-icon"></div>
    </div>
  </div>
</body>
</html>`

  await page.setContent(html)
  fs.mkdirSync('assets', { recursive: true })

  // 1. Generate 512x512 icon.png
  const pngBuffer = await page.screenshot({ omitBackground: true, type: 'png' })
  fs.writeFileSync('assets/icon.png', pngBuffer)
  console.log('Generated assets/icon.png (512x512)')

  // 2. Generate 256x256 for ICO
  await page.setViewportSize({ width: 256, height: 256 })
  // scale down
  const page256 = await browser.newPage({ viewport: { width: 256, height: 256 } })
  await page256.setContent(`
    <style>body { margin: 0; transform: scale(0.5); transform-origin: top left; }</style>
    ${html}
  `)
  const png256 = await page256.screenshot({ omitBackground: true, type: 'png' })
  await page256.close()

  // 3. Assemble Windows .ico file with 256x256 PNG
  // ICO Header: 6 bytes
  const header = Buffer.alloc(6)
  header.writeUInt16LE(0, 0) // Reserved
  header.writeUInt16LE(1, 2) // Type: 1 = ICO
  header.writeUInt16LE(1, 4) // Count: 1 image

  // ICO Directory Entry: 16 bytes
  const dirEntry = Buffer.alloc(16)
  dirEntry.writeUInt8(0, 0) // Width (0 means 256)
  dirEntry.writeUInt8(0, 1) // Height (0 means 256)
  dirEntry.writeUInt8(0, 2) // Palette (0)
  dirEntry.writeUInt8(0, 3) // Reserved (0)
  dirEntry.writeUInt16LE(1, 4) // Color planes (1)
  dirEntry.writeUInt16LE(32, 6) // Bits per pixel (32)
  dirEntry.writeUInt32LE(png256.length, 8) // Size of PNG data
  dirEntry.writeUInt32LE(22, 12) // Offset (6 + 16 = 22)

  const icoBuffer = Buffer.concat([header, dirEntry, png256])
  fs.writeFileSync('assets/icon.ico', icoBuffer)
  console.log('Generated assets/icon.ico')

  await browser.close()
}

generate().catch(console.error)

