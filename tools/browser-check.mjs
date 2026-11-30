/*
 * 浏览器验收：驱动本机已有的 Edge，走 CDP 截图 + 点击 + 收集控制台错误。
 *
 * 为什么不装 Playwright：这台机器上 Edge 已经在了，Node 22 又自带 WebSocket，
 * 于是「一个无头浏览器 + 几次点击 + 截图」这件事零依赖就能做完。为了它去下一个
 * 150MB 的 Chromium 副本、还要绕开 pnpm 的 minimumReleaseAge 供应链守卫，不划算。
 * 代价是拿不到 Playwright 那套自动等待与断言，等待得自己写（见 settle/waitFor）。
 *
 * 用法：`pnpm check:browser`（或 `node tools/browser-check.mjs`）。
 * 1420 上没人监听时它自己把 `pnpm dev` 起起来，跑完再关掉；已经有服务在跑就直接用，
 * 但会明确提示一句 —— 那个服务可能是旧的，测出来的结果就不是当前代码的。
 * 截图落在 tools/.shots/，控制台错误打在最后。
 */

import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { tmpdir } from 'node:os'
import { fileURLToPath } from 'node:url'

const ROOT = dirname(dirname(fileURLToPath(import.meta.url)))
const SHOTS = join(ROOT, 'tools', '.shots')
const APP_URL = process.env.APP_URL ?? 'http://localhost:1420'
const PORT = Number(process.env.CDP_PORT ?? 9222)
const EDGE =
  process.env.EDGE ?? 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe'
const VIEWPORT = { width: 1440, height: 900 }

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

/** 轮询等待，替代 Playwright 的自动等待 */
async function waitFor(fn, what, timeout = 20000) {
  const started = Date.now()
  for (;;) {
    const value = await fn()
    if (value) return value
    if (Date.now() - started > timeout) throw new Error(`等待超时：${what}`)
    await sleep(200)
  }
}

/** 一层薄薄的 CDP 客户端：send() 拿答复，on() 收事件 */
class Cdp {
  #ws
  #seq = 0
  #pending = new Map()
  #handlers = new Map()

  static async attach(port) {
    const client = new Cdp()
    // 先拿到某个页面的调试端点，再连上去
    const target = await waitFor(async () => {
      try {
        const list = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json())
        return list.find((t) => t.type === 'page' && t.webSocketDebuggerUrl)
      } catch {
        return null
      }
    }, 'Edge 的调试端口就绪')

    client.#ws = new WebSocket(target.webSocketDebuggerUrl)
    await new Promise((resolve, reject) => {
      client.#ws.addEventListener('open', resolve, { once: true })
      client.#ws.addEventListener('error', () => reject(new Error('CDP 连接失败')), {
        once: true,
      })
    })
    client.#ws.addEventListener('message', (event) => client.#route(JSON.parse(event.data)))
    return client
  }

  #route(msg) {
    if (msg.id !== undefined) {
      const slot = this.#pending.get(msg.id)
      if (!slot) return
      this.#pending.delete(msg.id)
      msg.error ? slot.reject(new Error(msg.error.message)) : slot.resolve(msg.result)
      return
    }
    for (const fn of this.#handlers.get(msg.method) ?? []) fn(msg.params)
  }

  send(method, params = {}) {
    const id = ++this.#seq
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject })
      this.#ws.send(JSON.stringify({ id, method, params }))
    })
  }

  on(method, fn) {
    if (!this.#handlers.has(method)) this.#handlers.set(method, [])
    this.#handlers.get(method).push(fn)
  }

  /** 在页面里跑一段表达式，返回它的值 */
  async evaluate(expression) {
    const { result, exceptionDetails } = await this.send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    })
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? '页面求值抛错')
    return result.value
  }

  close() {
    this.#ws?.close()
  }
}

function launchEdge() {
  const profile = join(tmpdir(), `yimi-cdp-${Date.now()}`)
  const proc = spawn(
    EDGE,
    [
      '--headless=new',
      `--remote-debugging-port=${PORT}`,
      `--user-data-dir=${profile}`,
      `--window-size=${VIEWPORT.width},${VIEWPORT.height}`,
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-gpu',
      '--hide-scrollbars',
      'about:blank',
    ],
    { stdio: 'ignore' },
  )
  return { proc, profile }
}

async function appIsUp() {
  try {
    const res = await fetch(APP_URL, { signal: AbortSignal.timeout(1500) })
    return res.ok
  } catch {
    return false
  }
}

/**
 * 1420 上没服务就自己起一个，返回收尾用的清理函数；已经有服务就直接用，返回 null。
 *
 * 这一步不值得省成「你自己先开个终端起 pnpm dev」：一旦 1420 上蹲着个旧的 dev server，
 * 检查会静默地测旧代码，而且它看起来是完全通过的 —— 比直接报错难查得多。
 */
async function ensureDevServer() {
  if (await appIsUp()) {
    console.log(`⚠️  ${APP_URL} 上已有服务，直接用它。若那个进程是旧的，下面测的就不是当前代码。\n`)
    return null
  }
  console.log(`启动 pnpm dev（${APP_URL} 上没人监听）…`)
  const proc = spawn('pnpm', ['dev'], { cwd: ROOT, stdio: 'ignore', shell: true })
  await waitFor(appIsUp, 'dev server 就绪', 60000)
  return () => {
    // Windows 上 shell:true 起出来的是 cmd.exe，pnpm 再拉起 vite —— 只杀直接子进程会留下
    // 孤儿 vite 继续占着 1420，下次跑就变成「用旧服务」了。必须整棵树一起杀。
    if (process.platform === 'win32') {
      spawnSync('taskkill', ['/T', '/F', '/PID', String(proc.pid)], { stdio: 'ignore' })
    } else {
      proc.kill()
    }
  }
}

async function main() {
  rmSync(SHOTS, { recursive: true, force: true })
  mkdirSync(SHOTS, { recursive: true })

  const stopDev = await ensureDevServer()
  const { proc, profile } = launchEdge()
  const problems = []
  let client

  try {
    client = await Cdp.attach(PORT)

    client.on('Runtime.consoleAPICalled', ({ type, args }) => {
      if (type !== 'error' && type !== 'warning') return
      problems.push(`[console.${type}] ${args.map((a) => a.value ?? a.description).join(' ')}`)
    })
    client.on('Runtime.exceptionThrown', ({ exceptionDetails }) => {
      problems.push(`[异常] ${exceptionDetails.exception?.description ?? exceptionDetails.text}`)
    })
    client.on('Log.entryAdded', ({ entry }) => {
      if (entry.level !== 'error') return
      // 带上 URL —— 光说「资源加载失败」定位不到是哪一个
      problems.push(`[${entry.source}] ${entry.text}${entry.url ? ` ← ${entry.url}` : ''}`)
    })

    // loadingFailed 事件里没有 URL，得自己按 requestId 记一份
    const requests = new Map()
    client.on('Network.requestWillBeSent', ({ requestId, request }) =>
      requests.set(requestId, request.url),
    )
    client.on('Network.loadingFailed', ({ requestId, errorText, canceled }) => {
      if (canceled) return
      problems.push(`[网络] ${errorText} ← ${requests.get(requestId) ?? requestId}`)
    })

    await client.send('Page.enable')
    await client.send('Runtime.enable')
    await client.send('Log.enable')
    await client.send('Network.enable')
    await client.send('Emulation.setDeviceMetricsOverride', { ...VIEWPORT, deviceScaleFactor: 1, mobile: false })

    const loaded = new Promise((resolve) => client.on('Page.loadEventFired', resolve))
    await client.send('Page.navigate', { url: APP_URL })
    await loaded

    // 等 React 挂载 + 字体/Semi 样式落定。没有 Playwright 的自动等待，只能实等。
    await waitFor(
      () => client.evaluate('!!document.querySelector(".dock")'),
      'Dock 挂载',
    )
    await sleep(1500)

    const shots = []
    const shot = async (name) => {
      const { data } = await client.send('Page.captureScreenshot', { format: 'png' })
      const file = join(SHOTS, `${name}.png`)
      writeFileSync(file, Buffer.from(data, 'base64'))
      shots.push(file)
      console.log(`  📷 ${name}`)
    }

    /** 放大局部。整屏截图里几十像素的东西看不清，能截图就得能凑近了看。 */
    const closeUp = async (name, selector, scale = 3) => {
      const box = await client.evaluate(`(() => {
        const r = document.querySelector(${JSON.stringify(selector)})?.getBoundingClientRect()
        return r ? { x: r.x, y: r.y, width: r.width, height: r.height } : null
      })()`)
      if (!box) throw new Error(`特写找不到元素：${selector}`)
      const { data } = await client.send('Page.captureScreenshot', {
        format: 'png',
        clip: { ...box, scale },
      })
      const file = join(SHOTS, `${name}.png`)
      writeFileSync(file, Buffer.from(data, 'base64'))
      shots.push(file)
      console.log(`  🔍 ${name}（${scale}× 放大）`)
    }

    const click = async (selector, label) => {
      const ok = await client.evaluate(`(() => {
        const el = document.querySelector(${JSON.stringify(selector)})
        if (!el) return false
        el.click()
        return true
      })()`)
      if (!ok) throw new Error(`找不到可点击元素：${selector}（${label}）`)
      await sleep(900)
    }

    console.log('桌面：')
    await shot('01-desktop')

    const dockLabels = await client.evaluate(
      '[...document.querySelectorAll(".dock__item")].map((e) => e.getAttribute("aria-label"))',
    )
    console.log(`  Dock 应用：${dockLabels.join(' / ')}`)

    if (!dockLabels.includes('日历')) throw new Error('Dock 里没有「日历」——应用没注册上')
    await click('.dock__item[aria-label="日历"]', '打开日历')
    await shot('02-calendar-window')
    await closeUp('02b-today-cell', '.cal-app__calendar', 3)

    // Semi 的月历是列优先 DOM，`.semi-calendar-month-grid-col` 是整列而不是单格。
    // 与其猜类名，不如按「叶子节点且文本就是个日号」来找，另外把结构打出来备查。
    const gridInfo = await client.evaluate(`(() => {
      const cells = [...document.querySelectorAll('.semi-calendar-month *')].filter(
        (el) => el.children.length === 0 && /^\\d{1,2}$/.test(el.textContent.trim()),
      )
      // Semi 量的是周行（renderWeekRow 上挂的 cellDom），不是日期数字
      const weekrow = document.querySelector('.semi-calendar-month-weekrow')
      const h = weekrow?.getBoundingClientRect().height ?? 0
      return {
        count: cells.length,
        weekrowHeight: Math.round(h * 10) / 10,
        gridHeight: document.querySelector('.semi-calendar-month')?.getBoundingClientRect().height,
        itemLimit: Math.max(0, Math.ceil((h - 60) / 24)),
      }
    })()`)
    console.log(`  周行高 ${gridInfo.weekrowHeight}px`)

    // 截图里今天那格像是出现了两个「15」，查一下到底渲染了什么
    const todayCell = await client.evaluate(`(() => {
      const li = document.querySelector('.semi-calendar-today')
      if (!li) return null
      const r = li.getBoundingClientRect()
      return {
        liClass: li.className,
        liText: li.textContent,
        rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)],
        spans: [...li.querySelectorAll('span')].map((s) => {
          const b = s.getBoundingClientRect()
          return { cls: s.className, text: s.textContent, x: Math.round(b.x), w: Math.round(b.width) }
        }),
      }
    })()`)
    console.log(`  今天格：${JSON.stringify(todayCell)}`)
    console.log(`  日格 ${gridInfo.count} 个，月历高 ${gridInfo.gridHeight}px`)
    console.log(`  → Semi 的 itemLimit = ${gridInfo.itemLimit}` +
      (gridInfo.itemLimit === 0 ? '（事件折成「有 N 项」）' : '（事件正常显示）'))

    // 点一个日期，看右栏日程列表有没有跟着变
    const clickedDay = await client.evaluate(`(() => {
      const cells = [...document.querySelectorAll('.semi-calendar-month *')].filter(
        (el) => el.children.length === 0 && /^\\d{1,2}$/.test(el.textContent.trim()),
      )
      const pick = cells.find((c) => c.textContent.trim() === '20') ?? cells[20]
      if (!pick) return null
      pick.click()
      return pick.textContent.trim()
    })()`)
    await sleep(900)
    console.log(`  点了 ${clickedDay} 号`)
    await shot('03-agenda')

    const agendaTitle = await client.evaluate(
      'document.querySelector(".cal-app__agenda-title")?.textContent',
    )
    console.log(`  右栏标题：${agendaTitle}`)

    await click('.cal-view__nav button[aria-label="下个月"]', '翻到下个月')
    await shot('04-next-month')

    // 换月后事件有没有跟着走、走到哪几号 —— 截图里数格子容易看错，直接问 DOM。
    // 注意：Semi 把事件条渲染成**绝对定位的浮层 li**（left/width 是百分比），并不在日格
    // 里面，所以父子关系问不出来，只能拿矩形求交。
    const novEvents = await client.evaluate(`(() => {
      const scope = document.querySelector('.cal-app__calendar')
      const cells = [...scope.querySelectorAll('.semi-calendar-month li')]
        .filter((el) => !el.className.includes('event-item'))
        .map((el) => ({
          text: el.textContent.trim(),
          r: el.getBoundingClientRect(),
        }))
      return [...scope.querySelectorAll('.cal-event')].map((e) => {
        const b = e.getBoundingClientRect()
        const cx = b.x + b.width / 2
        const cy = b.y + b.height / 2
        const hit = cells.find((c) => cx >= c.r.x && cx <= c.r.right && cy >= c.r.y && cy <= c.r.bottom)
        return { event: e.textContent, day: hit?.text ?? '（落在格外）' }
      })
    })()`)
    console.log(`  11 月事件：${novEvents.map((e) => `${e.day} 号 ${e.event}`).join('，')}`)

    await click('button[aria-label="日期与通知"]', '打开时钟弹层')
    await shot('05-clock-popover')

    // 弹层只显示当月，且**没有**导航条 —— 这是刻意的，顺带量一下它的周行高：
    // 252px 高度下 itemLimit 会算成 0，事件被 Semi 折成「有 N 项」，与抽包前一致
    const popover = await client.evaluate(`(() => {
      // 必须限定在弹层里查：背后那个日历窗口也是 .cal-view，全局查会串味
      const nav = document.querySelector('.dsk-panel__calendar .cal-view__nav')
      const weekrow = document.querySelector('.dsk-panel__calendar .semi-calendar-month-weekrow')
      const h = weekrow?.getBoundingClientRect().height ?? 0
      return {
        hasNav: !!nav,
        weekrowHeight: Math.round(h * 10) / 10,
        itemLimit: Math.max(0, Math.ceil((h - 60) / 24)),
        notices: document.querySelectorAll('.notice').length,
      }
    })()`)
    console.log(`  弹层：导航条 ${popover.hasNav ? '有' : '无'}；周行高 ${popover.weekrowHeight}px；` +
      `itemLimit ${popover.itemLimit}；通知 ${popover.notices} 条`)

    console.log(`\n截图 ${shots.length} 张 → ${SHOTS}`)
  } finally {
    client?.close()
    proc.kill()
    await sleep(600)
    // 无头 Edge 退出时还攥着 Crashpad 的指标文件，删不掉是常事 —— 临时目录而已，不值得报错
    try {
      rmSync(profile, { recursive: true, force: true, maxRetries: 3 })
    } catch {
      /* 交给系统清理 */
    }
    stopDev?.()
  }

  if (problems.length) {
    console.log(`\n⚠️  页面报了 ${problems.length} 条错误/告警：`)
    for (const p of [...new Set(problems)]) console.log(`   ${p}`)
    process.exitCode = 1
  } else {
    console.log('\n✅ 控制台干净，无错误无告警')
  }
}

await main()
