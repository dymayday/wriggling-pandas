'use strict'
const $ = (id) => document.getElementById(id)
const canvas = $('court'),
  focusCanvas = $('focus-court')
const { PI, sin, cos, hypot } = Math
const tau = PI * 2
const teams = [
  { base: '#078fcf', mid: '#25bffa', light: '#a1f3ff', shade: '#084f9f', deep: '#032557' },
  { base: '#de382e', mid: '#ff5738', light: '#ffb778', shade: '#992031', deep: '#48152b' },
]
const floor = document.createElement('canvas')
floor.width = canvas.width
floor.height = canvas.height
const miniFloor = document.createElement('canvas')
miniFloor.width = 320
miniFloor.height = 180
let c
const paths = new Map()
const path = (d, f, s, w = 1) => {
  if (!paths.has(d)) paths.set(d, new Path2D(d))
  const p = paths.get(d)
  if (f) {
    c.fillStyle = f
    c.fill(p)
  }
  if (s) {
    c.strokeStyle = s
    c.lineWidth = w
    c.stroke(p)
  }
}
function circle(x, y, r, f, s, w = 1) {
  c.beginPath()
  c.arc(x, y, r, 0, tau)
  if (f) {
    c.fillStyle = f
    c.fill()
  }
  if (s) {
    c.lineWidth = w
    c.strokeStyle = s
    c.stroke()
  }
}
function line(x, y, u, v, s, w = 1) {
  c.beginPath()
  c.moveTo(x, y)
  c.lineTo(u, v)
  c.strokeStyle = s
  c.lineWidth = w
  c.stroke()
}
function text(str, x, y, size, fill, weight = 800) {
  c.font = weight + ' ' + size + 'px "Avenir Next",system-ui,sans-serif'
  c.textBaseline = 'middle'
  c.textAlign = 'center'
  c.fillStyle = fill
  c.fillText(str, x, y)
}
function courtContext(surface) {
  const context = surface.getContext('2d', { alpha: false })
  const scale = surface.width / 960
  context.setTransform(scale, 0, 0, scale, 0, 0)
  context.lineCap = context.lineJoin = 'round'
  return context
}
function stadium() {
  c = courtContext(floor)
  let seed = 49608
  function random() {
    seed = (seed * 16807) % 2147483647
    return seed / 2147483647
  }
  c.fillStyle = '#09131f'
  c.fillRect(0, 0, 960, 540)
  for (let k = 0; k < 2450; k++) {
    const x = random() * 960,
      y = random() * 540
    if (x > 114 && x < 846 && y > 25 && y < 515) continue
    const colors = ['#285875', '#2f94be', '#6d5f56', '#c1885f', '#f28a70', '#9b463b', '#fff2b0']
    const r = 1.9 + random() * 4
    circle(x, y, r, colors[Math.floor(random() * colors.length)], '#071527', 1)
    circle(x - 1, y - r * 0.52, r * 0.38, '#ffefba70')
  }
  c.beginPath()
  c.roundRect(20, 20, 920, 500, 115)
  for (const [w, color] of [
    [31, '#0a131c'],
    [24, '#755234'],
    [20, '#ffcc78'],
    [16, '#513631'],
    [12, '#1d2931'],
    [4, '#cba464'],
  ]) {
    c.lineWidth = w
    c.strokeStyle = color
    c.stroke()
  }
  const lit = c.createRadialGradient(425, 222, 20, 465, 270, 550)
  lit.addColorStop(0, '#345363')
  lit.addColorStop(0.68, '#203743')
  lit.addColorStop(1, '#0e1d2d')
  c.fillStyle = lit
  c.fill()
  c.save()
  c.clip()
  for (let x = 0; x < 960; x += 80) {
    c.fillStyle = x % 160 ? '#0e1b2618' : '#bac6a804'
    c.fillRect(x, 0, 80, 540)
    line(x, 0, x, 540, '#00131f28')
  }
  for (let j = 0; j < 24000; j++) {
    c.fillStyle = random() > 0.5 ? '#eaf7ff0e' : '#01091b1b'
    c.fillRect(random() * 960, random() * 540, 1 + random() * 2, random() * 2)
  }
  for (let j = 0; j < 68; j++) {
    const x = random() * 960,
      y = random() * 540
    line(x, y, x + random() * 26 - 10, y + random() * 15 - 7, '#efffed12', 0.9)
  }
  c.setLineDash([6, 9])
  line(480, 38, 480, 502, '#fff1bd4a', 2)
  c.setLineDash([])
  for (const r of [91, 97, 182]) circle(480, 270, r, null, '#bfdece33', r === 97 ? 3 : 1.25)
  for (let a = 0; a < 60; a++) {
    const x = cos((a * tau) / 60),
      y = sin((a * tau) / 60),
      r = a % 5 ? 105 : 111
    line(480 + x * 102, 270 + y * 102, 480 + x * r, 270 + y * r, '#fff0bf66', 2)
  }
  for (const team of [0, 1]) {
    const color = teams[team]
    c.save()
    if (team) {
      c.translate(960, 0)
      c.scale(-1, 1)
    }
    const glow = c.createLinearGradient(15, 270, 220, 270)
    glow.addColorStop(0, color.base + 'bd')
    glow.addColorStop(0.55, color.base + '2e')
    glow.addColorStop(1, color.base + '00')
    c.fillStyle = glow
    c.fillRect(0, 162, 220, 216)
    c.beginPath()
    c.arc(20, 270, 186, -1.43, 1.43)
    c.strokeStyle = color.light + '5a'
    c.lineWidth = 2
    c.stroke()
    for (let j = 0; j < 2; j++) {
      const x = 53 + j * 19
      path('M' + (x + 14) + ' 241l-20 29 20 29', null, color.light + '88', 8)
    }
    for (let j = 0; j < 10; j++) line(23, 166 + j * 22, 32, 166 + j * 22, color.light + '66', 2)
    c.save()
    c.shadowColor = color.mid
    c.shadowBlur = 22
    line(116, 162, 116, 378, color.mid, 9)
    line(116, 162, 116, 378, color.light, 3)
    for (const y of [162, 378]) {
      line(25, y, 116, y, color.mid, 4)
      circle(116, y, 7, color.light, color.base, 3)
    }
    c.restore()
    c.restore()
  }
  c.restore()
  c.lineWidth = 1.5
  for (let x = 143; x <= 820; x += 37) for (const y of [11, 529]) circle(x, y, 2.6, '#e3b671', '#432c28', 1)
  for (const team of [0, 1]) {
    const x = team ? 862 : 98
    c.save()
    c.translate(x, 270)
    c.rotate(team ? PI / 2 : -PI / 2)
    text(team ? 'R E D' : 'B L U E', 0, 0, 12, teams[team].light)
    c.restore()
  }
  miniFloor.getContext('2d', { alpha: false }).drawImage(floor, 0, 0, miniFloor.width, miniFloor.height)
}
function head(x, y, team, dir, stun, hooked) {
  const t = teams[team]
  c.save()
  c.translate(x, y)
  if (dir < 0) c.scale(-1, 1)
  c.rotate(stun ? 0.3 : -0.08)
  c.shadowColor = '#010919aa'
  c.shadowBlur = 8
  c.shadowOffsetY = 6
  const outline =
    'M-24 5L-28 -3L-22 -6L-24 -26Q-17 -25 -6 -15Q2 -18 11 -14L22 -23L21 -5L25 2L21 4Q25 17 6 22L-10 20L-23 13L-18 11Z'
  path(outline, t.base, '#091626', 3.4)
  c.shadowColor = 'transparent'
  path('M-20 -21L-9 -13L-19 -8Z M13 -12L19 -19L18 -7Z', t.deep)
  path('M-21 0L-9 -8L-2 -7L3 -2L11 -10L20 -5L17 1L11 -2L5 5L0 4L-9 -2Z', t.light)
  path('M-20 5Q-12 5 -3 10L2 6L10 7L20 3Q23 14 9 18Q-6 21 -15 13L-10 13Z', '#fff1d6')
  path('M-12 -3L-1 1Q-9 10 -12 -3M10 1L17 -4Q17 7 10 1Z', '#061829')
  if (stun) {
    for (const u of [-7, 14]) {
      line(u - 3, -4, u + 3, 3, '#fff', 2)
      line(u + 3, -4, u - 3, 3, '#fff', 2)
    }
  }
  path('M0 7Q6 4 12 7L6 12Z', '#102235')
  path('M0 13Q3 16 6 12Q9 15 12 13', null, '#152031', 1.35)
  if (hooked) circle(-22, 8, 4, '#ffd472', '#815028', 1.5)
  c.restore()
}
function brass(x, y, r, ring = false, lit = false) {
  c.save()
  c.translate(x, y)
  const g = c.createLinearGradient(-r, -r, r, r)
  for (const [where, col] of [
    [0, '#8e5023'],
    [0.22, '#fff1a2'],
    [0.45, '#e29a38'],
    [0.64, '#ffdb71'],
    [0.82, '#ba6b22'],
    [1, '#582f15'],
  ])
    g.addColorStop(where, col)
  const w = ring ? 12 : 5
  c.shadowBlur = lit ? 22 : 8
  c.shadowColor = lit ? '#ffbb3d' : '#01070a'
  c.shadowOffsetY = lit ? 0 : 5
  circle(0, 3, r, ring ? null : '#71401e', '#382419', w + 3)
  c.shadowColor = 'transparent'
  circle(0, 0, r, ring ? null : '#c68432', g, w)
  circle(0, 0, r - w / 2, ring ? null : g, '#593919', 1.35)
  c.beginPath()
  c.arc(0, 0, r - 1, 3.45, 4.85)
  c.lineWidth = 2.5
  c.strokeStyle = '#fff2af'
  c.stroke()
  if (!ring) {
    circle(0, -2, 10, null, '#7840198c', 1.2)
    line(-4, 1, 4, -5, '#794522', 3)
  } else {
    path('M-24 -23L-18 -23L-15 -31L-14 -23L-8 -22L-15 -20L-17 -12L-18 -20Z', '#fffdee')
  }
  c.restore()
}
function drawRope(r, i, detailed) {
  const t = teams[i],
    pts = r.pts
  const cord = new Path2D()
  cord.moveTo(pts[0].x, pts[0].y)
  for (let j = 1; j < pts.length - 1; j++) {
    const a = pts[j],
      b = pts[j + 1]
    cord.quadraticCurveTo(a.x, a.y, (a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
  }
  cord.lineTo(pts.at(-1).x, pts.at(-1).y)
  if (!detailed) {
    c.lineWidth = 24
    c.strokeStyle = t.deep
    c.stroke(cord)
    c.lineWidth = 13
    c.strokeStyle = t.mid
    c.stroke(cord)
    return
  }
  c.save()
  c.translate(0, 5)
  c.strokeStyle = '#040c1caf'
  c.lineWidth = 24
  c.stroke(cord)
  c.restore()
  for (const [color, w] of [
    [t.deep, 23],
    [t.shade, 19],
    [t.base, 15],
    [t.mid, 8],
  ]) {
    c.lineWidth = w
    c.strokeStyle = color
    c.stroke(cord)
  }
  for (let j = 1; j < pts.length; j++) {
    const a = pts[j - 1],
      b = pts[j],
      n = Math.max(1, Math.round(hypot(b.x - a.x, b.y - a.y) / 7))
    for (let k = 0; k < n; k++) {
      c.save()
      c.translate(a.x + ((b.x - a.x) * (k + 0.5)) / n, a.y + ((b.y - a.y) * (k + 0.5)) / n)
      c.rotate(Math.atan2(b.y - a.y, b.x - a.x))
      path('M-4 -8Q4 -4 4 8', null, t.deep + 'ac', 2.4)
      path('M-2 -7Q2 -4 3 3', null, t.light + '99', 2)
      c.restore()
    }
  }
  const end = pts.at(-1)
  circle(end.x, end.y, 9, t.shade, t.deep, 2)
  circle(end.x, end.y, 5, t.light)
}
const tickMs = 1000 / 60
const boardsPerPage = 16
const statsHeader = 16
const historyColumns = 6
const arenaFields = 153
const playerOffset = 139
const playerFields = 7
const heatNames = ['Inherited', 'Blue variation', 'Red variation']
const focusContext = courtContext(focusCanvas)
const duelContext = courtContext(canvas)
const colors = ['#84e4ff', '#ff9981', '#ffda8e']
const speedButtons = Array.from(document.querySelectorAll('[data-speed]'))
const generationEntry = $('generation-entry')
const generationNumber = $('generation-number')
const generationLimit = 9_999_999
const rules = $('rules')
const keys = new Set()
const moveKeys = ['ArrowLeft', 'KeyA', 'ArrowRight', 'KeyD', 'ArrowUp', 'KeyW', 'ArrowDown', 'KeyS']
const duelKeys = ['Space', 'KeyE', 'KeyP', 'Escape', 'Enter']
let engine,
  stats,
  frame,
  mode = 'population',
  phase = 'ready',
  populationPaused = false,
  speed = 1,
  generationRun = null,
  batch = 0,
  focusIndex = null,
  lastHistoryGeneration = 0,
  previous = null,
  lastPopulationPaint = -Infinity,
  populationDirty = true,
  populationTicks = 0,
  duelElapsed = 0,
  aim,
  activePointer = null,
  snap = false,
  peg = false,
  audio,
  muted = true

function element(tag, className) {
  const node = document.createElement(tag)
  if (className) node.className = className
  return node
}
function label(node, msg) {
  if (node.textContent !== msg) node.textContent = msg
}
function teamName(team) {
  return team === 0 ? 'Blue' : 'Red'
}
function ordinal(index) {
  return String(index + 1).padStart(2, '0')
}
function slotName(side, slot) {
  return teamName(side) + ' ' + ordinal(slot)
}
function clockText(ticks) {
  const seconds = Math.floor(Math.max(0, ticks) / 60)
  return String(Math.floor(seconds / 60)).padStart(2, '0') + ':' + String(seconds % 60).padStart(2, '0')
}
function outcome(goal, ended) {
  if (goal === 0 || goal === 1) return teamName(goal) + ' wins'
  return ended ? 'Draw' : 'In play'
}
function copyFloats(ptr, length) {
  return new Float32Array(engine.memory.buffer, ptr, length).slice()
}
function readStats() {
  const ptr = engine.stats()
  const header = new Float32Array(engine.memory.buffer, ptr, statsHeader)
  return copyFloats(ptr, statsHeader + historyColumns * header[13])
}
function decode(d) {
  const ropes = [18, 77].map((i, index) => ({
    jam: d[136 + index],
    canBrace: d[138],
    hook: d[i],
    stun: d[i + 1],
    charge: d[i + 2],
    cd: d[i + 3],
    brace: d[i + 4],
    burst: d[i + 5],
    grip: Math.min(1, d[i + 7] / 36),
    pts: Array.from({ length: 17 }, (_, k) => ({ x: d[i + 8 + k * 3], y: d[i + 9 + k * 3] })),
  }))
  return {
    x: d[0],
    y: d[1],
    scores: [d[2], d[3]],
    goal: d[4],
    gen: d[5],
    genes: d[6],
    tick: d[7],
    pegs: Array.from({ length: 5 }, (_, k) => [d[8 + 2 * k], d[9 + 2 * k]]),
    ropes,
  }
}
function readArena(index) {
  const ptr = engine.arena(index)
  const d = new Float32Array(engine.memory.buffer, ptr, arenaFields)
  return {
    ...decode(d),
    players: [0, 1].map((side) => {
      const offset = playerOffset + side * playerFields
      const body = 18 + side * 59
      return {
        slot: d[offset],
        fitness: d[offset + 1],
        neurons: d[offset + 2],
        genes: d[offset + 3],
        closed: d[offset + 4] === 1,
        wantsSnap: d[offset + 5] === 1,
        wantsPeg: d[offset + 6] === 1,
        curls: [d[body + 13], d[body + 55]],
      }
    }),
  }
}
function readDuel() {
  return decode(copyFloats(engine.snapshot(), 139))
}
function banner(labelText, x, y, color) {
  c.font = '850 17px system-ui'
  const width = c.measureText(labelText).width + 36
  c.beginPath()
  c.roundRect(x - width / 2, y - 17, width, 34, 17)
  c.fillStyle = '#081822e8'
  c.fill()
  c.strokeStyle = color + '99'
  c.lineWidth = 1.4
  c.stroke()
  text(labelText, x, y, 17, color, 850)
}
function drawCourt(context, match, now, view) {
  const { x, y, ropes, pegs } = match
  const detailed = view !== 'thumbnail'
  const duelView = view === 'duel'
  c = context
  c.drawImage(detailed ? floor : miniFloor, 0, 0, 960, 540)
  if (duelView && phase === 'ready') {
    c.save()
    c.setLineDash([2, 12])
    line(325, 270, 435, 270, teams[0].light, 4)
    c.restore()
    const lead = 330 + ((now * 0.09) % 94)
    line(lead, 261, lead + 11, 270, '#90edff', 4)
    line(lead + 11, 270, lead, 279, '#90edff', 4)
    circle(x, y, 47 + sin(now / 210) * 4, null, '#ffd16a99', 2)
  }
  if (duelView && aim) {
    circle(aim.x, aim.y, 14, null, teams[0].light, 2)
    circle(aim.x, aim.y, 3, teams[0].light)
  }
  for (let j = 0; j < 3; j++) {
    if (pegs[j][0] <= 0) continue
    if (detailed) brass(...pegs[j], 18)
    else circle(...pegs[j], 18, '#c7853a', '#ffdb8c', 4)
  }
  ropes.forEach((r, i) => {
    const a = r.pts[0]
    drawRope(r, i, detailed)
    if (r.hook) {
      c.save()
      if (r.charge) c.setLineDash([6, 5])
      line(a.x, a.y, x, y, teams[i].deep, 11)
      line(a.x, a.y, x, y, r.charge ? '#ffc853' : teams[i].mid, detailed ? 6 : 9)
      c.restore()
    }
    if (r.burst)
      circle(
        a.x,
        a.y,
        26 + Math.max(0, 18 - r.burst) * 2.9,
        null,
        teams[i].light +
          Math.min(255, Math.round(r.burst * 10))
            .toString(16)
            .padStart(2, '0'),
        3,
      )
    if (r.charge) circle(a.x, a.y, 27 + r.charge * 0.8, null, '#ffe5a0', 4)
  })
  for (let j = 3; j < 5; j++)
    if (pegs[j][0] > 0) {
      const on = ropes[j - 3].brace > 0
      const color = teams[j - 3].mid
      if (detailed) brass(...pegs[j], 18, false, on)
      else circle(...pegs[j], 18, '#9d632b')
      circle(...pegs[j], 15, null, color, on ? 5 : 2)
    }
  if (detailed) brass(x, y, 27, true, true)
  else circle(x, y, 24, null, '#ffdf80', 11)
  ropes.forEach((r, i) => {
    const a = r.pts[0],
      b = r.pts[1]
    head(a.x, a.y, i, r.hook ? x - a.x : a.x - b.x, r.stun, r.hook)
  })
  if (duelView && phase === 'ready') {
    banner('DRAG OR STEER TO PLAY', 480, 70, '#ffdb8e')
    banner('YOU', 295, 214, teams[0].light)
    banner(match.gen ? 'CHAMPION' : 'FOUNDER', 665, 214, teams[1].light)
  } else if (duelView && phase === 'playing' && match.tick < stats[3]) {
    const r = ropes[0]
    const tip = r.stun
      ? 'LOOSE!'
      : r.charge
        ? 'SLACK…'
        : r.burst
          ? 'SNAP!'
          : r.jam
            ? 'SNAGGED'
            : r.brace
              ? 'BRACED'
              : r.hook
                ? ropes[1].hook
                  ? 'TUG OF WAR'
                  : '← PULL HOME'
                : 'CHASE THE RING'
    banner(tip, 480, y < 122 ? 480 : 60, r.charge || r.burst ? '#ffd785' : '#a1efff')
  }
}

const tiles = Array.from({ length: boardsPerPage }, () => {
  const button = element('button', 'tile')
  const preview = element('canvas')
  const copy = element('span', 'tile-copy')
  const blue = element('span', 'slot sky')
  const red = element('span', 'slot fire')
  const score = element('span', 'tile-score')
  const blueScore = element('span', 'sky')
  const redScore = element('span', 'fire')
  const state = element('span', 'tile-state')
  button.type = 'button'
  preview.width = miniFloor.width
  preview.height = miniFloor.height
  preview.setAttribute('aria-hidden', 'true')
  score.append(blueScore, ' – ', redScore)
  copy.append(blue, score, red)
  button.append(preview, state, copy)
  $('tiles').append(button)
  const tile = { button, context: courtContext(preview), blue, red, blueScore, redScore, state, index: 0 }
  button.onclick = () => selectCourt(tile.index)
  return tile
})
const focusPlayers = ['blue', 'red'].map((side) => ({
  name: $('focus-' + side + '-name'),
  score: $('focus-' + side + '-score'),
  fitness: $('focus-' + side + '-fitness'),
  body: $('focus-' + side + '-body'),
  signals: $('focus-' + side + '-signals'),
}))

function selectCourt(index) {
  if (!stats || !Number.isInteger(index) || index < 0 || index >= stats[12]) return
  focusIndex = index
  batch = Math.floor(index / boardsPerPage)
  $('court-list').hidden = true
  $('focus-panel').hidden = false
  paintPopulation(performance.now())
  $('back-to-courts').focus()
}
function showCourts() {
  const tile = tiles[focusIndex % boardsPerPage]
  focusIndex = null
  $('focus-panel').hidden = true
  $('court-list').hidden = false
  paintPopulation(performance.now())
  tile.button.focus()
}
function cycleBatch(direction) {
  const pageCount = Math.ceil(stats[12] / boardsPerPage)
  batch = (batch + direction + pageCount) % pageCount
  paintPopulation(performance.now())
}
$('back-to-courts').onclick = showCourts
$('previous-batch').onclick = () => cycleBatch(-1)
$('next-batch').onclick = () => cycleBatch(1)
$('blue-leader').onclick = () => selectCourt(stats[4])
$('red-leader').onclick = () => selectCourt(stats[5])
function resetPopulationTiming() {
  previous = null
  populationTicks = 0
}
function generationPosition() {
  const [generation, heat, tick, ticksInHeat] = stats
  return generation + (heat + tick / ticksInHeat) / heatNames.length
}
function updateGenerationProgress() {
  const { target, start } = generationRun
  const progress = $('generation-progress')
  label($('generation-run-label'), 'Fast-forward to generation ' + target.toLocaleString())
  label($('generation-run-position'), 'Now ' + stats[0].toLocaleString())
  const distance = target - start
  progress.value = distance > 0 ? (generationPosition() - start) / distance : 1
}
function syncGenerationControls() {
  const editing = !generationEntry.hidden
  const seeking = generationRun !== null
  const run = $('generation-run')
  const jump = $('generation-jump')
  const showRun = seeking && !editing
  const next = $('next-round')
  next.disabled = editing
  next.classList.toggle('stopping', seeking)
  next.title = seeking ? 'Stop fast-forwarding' : 'Fast-forward to the next generation'
  label($('round-label'), seeking ? 'Stop' : 'Next round')
  jump.setAttribute('aria-expanded', String(editing))
  run.hidden = !showRun
  if (showRun) updateGenerationProgress()
  label($('population-pause'), !seeking && populationPaused ? 'Resume' : 'Pause')
  label($('run-state'), editing ? 'Choosing generation' : seeking ? 'Fast-forwarding' : populationPaused ? 'Population paused' : 'Population live')
  $('run-dot').classList.toggle('paused', editing || (!seeking && populationPaused))
  $('run-dot').classList.toggle('seeking', showRun)
  resetPopulationTiming()
  populationDirty = true
}
function setGenerationError(message) {
  label($('generation-error'), message)
  if (message) generationNumber.setAttribute('aria-invalid', 'true')
  else generationNumber.removeAttribute('aria-invalid')
}
function openGenerationEntry() {
  stats = readStats()
  generationNumber.value = ''
  setGenerationError('')
  generationEntry.hidden = false
  syncGenerationControls()
  generationNumber.focus()
}
function closeGenerationEntry() {
  const restoreFocus = generationEntry.contains(document.activeElement)
  generationEntry.hidden = true
  if (restoreFocus) $('generation-jump').focus({ preventScroll: true })
}
function cancelGenerationEntry() {
  closeGenerationEntry()
  syncGenerationControls()
}
function startGenerationRun(target) {
  generationRun = { target, start: generationPosition() }
  label($('generation-announcement'), 'Fast-forwarding to generation ' + target.toLocaleString() + '.')
  syncGenerationControls()
}
function stopGenerationRun(reached = false) {
  const { target } = generationRun
  generationRun = null
  label($('generation-announcement'), reached ? 'Reached generation ' + target.toLocaleString() + '.' : 'Fast-forward cancelled.')
  syncGenerationControls()
}
function nextGeneration() {
  if (generationRun) {
    stopGenerationRun()
    return
  }
  stats = readStats()
  if (stats[0] < generationLimit) startGenerationRun(stats[0] + 1)
  else label($('generation-announcement'), 'Generation 9,999,999 is the last fast-forward target.')
}
function setPopulationSpeed(next) {
  speed = next
  populationTicks = 0
  for (const button of speedButtons) {
    button.setAttribute('aria-pressed', String(Number(button.dataset.speed) === speed))
  }
}
$('generation-jump').onclick = () => {
  if (generationEntry.hidden) openGenerationEntry()
  else cancelGenerationEntry()
}
$('generation-entry-cancel').onclick = cancelGenerationEntry
$('next-round').onclick = nextGeneration
generationNumber.oninput = () => setGenerationError('')
generationEntry.onkeydown = (event) => {
  if (event.key === 'Enter' && (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey)) event.preventDefault()
}
generationEntry.onsubmit = (event) => {
  event.preventDefault()
  const value = generationNumber.value
  const target = Number(value)
  if (!/^\d{1,7}$/.test(value) || target < 1) {
    setGenerationError('Enter a whole number from 1 to 9,999,999.')
    generationNumber.focus()
    return
  }
  if (target <= stats[0]) {
    setGenerationError('Enter a generation after ' + stats[0].toLocaleString() + '.')
    generationNumber.focus()
    return
  }
  closeGenerationEntry()
  startGenerationRun(target)
}
$('population-pause').onclick = () => {
  populationPaused = generationRun !== null || !populationPaused
  if (generationRun) stopGenerationRun()
  else syncGenerationControls()
}
for (const button of speedButtons) {
  button.onclick = () => setPopulationSpeed(Number(button.dataset.speed))
}
function formatFitness(value) {
  return value.toFixed(2)
}
function drawChart(id, rows, series, bounds) {
  const chart = $(id)
  const chartContext = chart.getContext('2d')
  const { width, height } = chart
  const values = rows.flatMap((row) => series.map(([column]) => row[column]))
  let low = bounds ? bounds[0] : Math.min(...values)
  let high = bounds ? bounds[1] : Math.max(...values)
  if (low === high) {
    low = Math.min(0, low)
    high = Math.max(low + 1, high)
  }
  const left = 76,
    right = width - 14,
    top = 19,
    bottom = height - 13
  const px = (index) =>
    rows.length === 1 ? (left + right) / 2 : left + ((right - left) * index) / (rows.length - 1)
  const py = (value) => bottom - ((bottom - top) * (value - low)) / (high - low)
  chartContext.clearRect(0, 0, width, height)
  chartContext.textAlign = 'right'
  chartContext.textBaseline = 'middle'
  chartContext.font = '21px ui-monospace, monospace'
  chartContext.fillStyle = '#b7c9d1'
  chartContext.strokeStyle = '#35505c'
  chartContext.lineWidth = 1
  for (const value of [low, high]) {
    const y = py(value)
    chartContext.fillText(Number(value.toPrecision(3)).toString(), left - 9, y)
    chartContext.beginPath()
    chartContext.moveTo(left, y)
    chartContext.lineTo(right, y)
    chartContext.stroke()
  }
  for (const [column, color] of series) {
    chartContext.beginPath()
    rows.forEach((row, index) => {
      if (index === 0) chartContext.moveTo(px(index), py(row[column]))
      else chartContext.lineTo(px(index), py(row[column]))
    })
    chartContext.strokeStyle = color
    chartContext.lineWidth = 4
    chartContext.stroke()
    chartContext.beginPath()
    chartContext.arc(px(rows.length - 1), py(rows.at(-1)[column]), 5.5, 0, tau)
    chartContext.fillStyle = color
    chartContext.fill()
  }
}
function drawHistory() {
  const length = stats[13]
  if (!length) return
  const latest = stats[statsHeader + historyColumns * (length - 1)]
  if (lastHistoryGeneration === latest) return
  lastHistoryGeneration = latest
  const rows = Array.from({ length }, (_, index) => {
    const offset = statsHeader + historyColumns * index
    return stats.subarray(offset, offset + historyColumns)
  })
  const first = rows[0][0]
  label($('history-range'), first === latest ? 'Generation ' + latest : 'Generations ' + first + '–' + latest)
  $('history-empty').hidden = true
  $('replays').hidden = false
  const select = $('season')
  const last = Number(select.value)
  const followLatest = select.selectedIndex <= 0
  select.replaceChildren(
    ...rows
      .slice()
      .reverse()
      .map((row) => new Option('Gen ' + row[0], row[0])),
  )
  if (!followLatest && last >= first) select.value = String(last)
  $('trends').hidden = false
  $('history-data').hidden = false
  const tableRows = rows.map(([generation, blue, red, hooked, snaps, braces]) => {
    const row = element('tr')
    for (const value of [
      generation,
      formatFitness(blue),
      formatFitness(red),
      hooked.toFixed(1),
      snaps,
      braces,
    ]) {
      const cell = element('td')
      cell.textContent = value
      row.append(cell)
    }
    return row
  })
  $('history-rows').replaceChildren(...tableRows)
  drawChart('fitness-chart', rows, [
    [1, colors[0]],
    [2, colors[1]],
  ])
  drawChart('hook-chart', rows, [[3, colors[2]]], [0, 100])
  drawChart('action-chart', rows, [
    [4, colors[0]],
    [5, colors[2]],
  ])
}
function populationHud() {
  const [generation, heat, tick, ticksInHeat, blueLeader, redLeader, , , hooks, snaps, braces, goals, total] =
    stats
  label($('gen'), 'Generation ' + generation)
  if (generationRun && generationEntry.hidden) updateGenerationProgress()
  label($('heat-label'), 'Heat ' + (heat + 1) + ' of 3 · ' + heatNames[heat])
  label($('heat-time'), clockText(tick) + ' / ' + clockText(ticksInHeat))
  $('heat-progress').max = ticksInHeat
  $('heat-progress').value = tick
  label($('heat-goals'), String(goals))
  label($('hooks'), String(hooks))
  label($('snaps'), String(snaps))
  label($('braces'), String(braces))
  label($('challenge'), generation === 1 ? 'Challenge red founder' : 'Challenge red champion')
  for (const [side, index, id] of [[0, blueLeader, 'blue-leader'], [1, redLeader, 'red-leader']]) {
    const button = $(id)
    const available = index >= 0 && index < total
    button.disabled = !available
    if (available) {
      const ptr = engine.arena(index) + 4 * (playerOffset + side * playerFields)
      const [slot] = new Float32Array(engine.memory.buffer, ptr, 1)
      label(button, slotName(side, slot) + ' · Leader')
      button.title = 'Inspect court ' + ordinal(index)
    }
  }
  label($('batch-label'), batch + 1 + ' / ' + Math.ceil(total / boardsPerPage))
  const first = batch * boardsPerPage
  const last = Math.min(total, first + boardsPerPage)
  label($('court-range'), 'Courts ' + ordinal(first) + '–' + ordinal(last - 1) + ' of ' + total + ' · ' + total * 2 + ' players')
}
function paintTiles(now) {
  const first = batch * boardsPerPage
  for (const [i, tile] of tiles.entries()) {
    tile.index = first + i
    tile.button.hidden = tile.index >= stats[12]
    if (tile.button.hidden) continue
    const match = readArena(tile.index)
    const blue = slotName(0, match.players[0].slot)
    const red = slotName(1, match.players[1].slot)
    const ended = match.goal >= 0 || match.tick >= stats[3]
    const court = 'Court ' + ordinal(tile.index)
    const result = outcome(match.goal, ended)
    const description = court + ', ' + blue + ' ' + match.scores[0] + ', ' + red + ' ' + match.scores[1] + ', ' + result
    if (tile.button.dataset.board !== String(tile.index)) tile.button.dataset.board = tile.index
    if (tile.button.getAttribute('aria-label') !== description) tile.button.setAttribute('aria-label', description)
    label(tile.blue, ordinal(match.players[0].slot))
    label(tile.red, ordinal(match.players[1].slot))
    label(tile.blueScore, String(match.scores[0]))
    label(tile.redScore, String(match.scores[1]))
    label(tile.state, ended ? court + ' · ' + result : court)
    tile.state.dataset.ended = String(ended)
    drawCourt(tile.context, match, now, 'thumbnail')
  }
}
function paintFocus(now) {
  const match = readArena(focusIndex)
  label($('focus-title'), 'Court ' + ordinal(focusIndex))
  label($('focus-result'), outcome(match.goal, match.goal >= 0 || match.tick >= stats[3]))
  for (const [side, player] of match.players.entries()) {
    const display = focusPlayers[side]
    const grip = match.ropes[side].hook ? 'Hooked' : 'Unhooked'
    label(display.name, slotName(side, player.slot))
    label(display.score, String(match.scores[side]))
    label(display.fitness, 'Fitness ' + formatFitness(player.fitness))
    label(display.body, player.genes + ' genes · ' + player.neurons + ' neurons · ' + grip)
    label(
      display.signals,
      'Grip ' + (player.closed ? 'closed' : 'open') +
        ' · Snap ' + (player.wantsSnap ? 'yes' : 'no') +
        ' · Peg ' + (player.wantsPeg ? 'yes' : 'no') +
        ' · Curl ' + player.curls.map((value) => value.toFixed(2)).join(' / '),
    )
  }
  drawCourt(focusContext, match, now, 'featured')
}
function paintPopulation(now) {
  stats = readStats()
  populationHud()
  if (focusIndex === null) paintTiles(now)
  else paintFocus(now)
  drawHistory()
  lastPopulationPaint = now
  populationDirty = false
}
function advancePopulation(delta) {
  populationTicks = Math.min(12, populationTicks + (delta / tickMs) * speed)
  const deadline = performance.now() + 7
  while (populationTicks >= 1 && performance.now() < deadline) {
    const ticks = Math.min(2, Math.floor(populationTicks))
    engine.train(ticks)
    populationTicks -= ticks
  }
}
function advanceGenerationRun() {
  const deadline = performance.now() + 11
  do {
    if (engine.seek(generationRun.target, 4)) {
      stopGenerationRun(true)
      return
    }
  } while (performance.now() < deadline)
}
function sound(freq, duration, fall = 0.6) {
  if (!audio || muted) return
  const oscillator = audio.createOscillator(),
    gain = audio.createGain(),
    now = audio.currentTime
  oscillator.type = 'sine'
  oscillator.frequency.setValueAtTime(freq, now)
  oscillator.frequency.exponentialRampToValueAtTime(freq * fall, now + duration)
  gain.gain.setValueAtTime(0.085, now)
  gain.gain.exponentialRampToValueAtTime(0.0001, now + duration)
  oscillator.connect(gain)
  gain.connect(audio.destination)
  oscillator.start()
  oscillator.stop(now + duration)
}
function clearInput() {
  keys.clear()
  aim = null
  activePointer = null
  snap = false
  peg = false
}
function duelHud() {
  const me = frame.ropes[0]
  const left = Math.max(0, stats[3] - frame.tick)
  const ready = phase === 'ready'
  const active = phase === 'playing'
  label($('clock'), left === 0 && active ? 'Overtime' : clockText(left + 59))
  $('clock').classList.toggle('hurry', left <= 5 * 60)
  label($('blue'), String(frame.scores[0]))
  label($('red'), String(frame.scores[1]))
  label(
    $('state'),
    ready
      ? 'Steer blue toward the gold ring'
      : phase === 'paused'
        ? 'Match paused'
        : !active
          ? 'Rally over'
          : me.stun
            ? 'Grip lost'
            : me.hook
              ? me.charge
                ? 'Aim your snap'
                : me.jam
                  ? 'Snagged. Snap or steer clear.'
                  : me.brace
                    ? 'Braced. Snap for extra power.'
                    : 'Pull toward the left goal'
              : 'Touch the ring to hook it',
  )
  label($('rival-name'), frame.gen ? 'Red champion' : 'Red founder')
  label(
    $('training'),
    (frame.gen ? 'Red champion · ' : 'Red founder · ') + frame.genes + ' genes · Population paused',
  )
  $('snap').disabled = !active || !me.hook || me.cd > 0
  $('peg').disabled = !active || !me.canBrace
  const winding = me.hook && !me.cd && me.grip < 1 && !me.brace
  $('snap').style.background = winding
    ? 'linear-gradient(90deg,#8febff ' + Math.round(100 * me.grip) + '%,#5897ac 0%)'
    : ''
  label($('snap').firstElementChild, me.cd ? (me.cd / 60).toFixed(1) + ' s' : 'Snap')
  label($('peg').firstElementChild, me.brace ? 'Braced' : frame.pegs[3][0] > 0 ? 'Peg used' : 'Brace')
  $('pause').disabled = !active && phase !== 'paused'
  label($('pause'), phase === 'paused' ? 'Resume' : 'Pause')
}
function changePhase(next) {
  phase = next
  if (phase === 'playing') canvas.focus({ preventScroll: true })
  clearInput()
  duelElapsed = 0
  previous = null
  const done = phase === 'won',
    stop = phase === 'paused',
    between = phase === 'point'
  $('veil').hidden = !(done || stop || between)
  if (!$('veil').hidden) {
    const win = frame.goal === 0
    label(
      $('message'),
      stop ? 'Time out' : done ? (win ? 'You win!' : 'Champion wins!') : win ? 'Blue scores!' : 'Red scores!',
    )
    $('message').style.color = stop ? colors[2] : teams[frame.goal].light
    label(
      $('result'),
      stop ? 'Your rally is frozen.' : frame.scores.join(' – ') + (done ? ' · Match complete' : ''),
    )
    label($('go'), stop ? 'Resume' : done ? 'Rematch' : 'Next rally')
    $('restart').hidden = !stop
  }
  duelHud()
}
function showDuel() {
  if (!engine) return
  engine.challenge()
  frame = readDuel()
  mode = 'duel'
  resetPopulationTiming()
  $('population').hidden = true
  $('challenge').hidden = true
  $('return').hidden = false
  $('duel').hidden = false
  changePhase('ready')
  drawCourt(duelContext, frame, performance.now(), 'duel')
  canvas.focus({ preventScroll: true })
}
function showPopulation() {
  mode = 'population'
  clearInput()
  resetPopulationTiming()
  $('duel').hidden = true
  $('return').hidden = true
  $('challenge').hidden = false
  $('population').hidden = false
  paintPopulation(performance.now())
  $('challenge').focus({ preventScroll: true })
}
function proceed() {
  if (phase === 'paused' || phase === 'ready') changePhase('playing')
  else if (phase === 'point') {
    engine.serve()
    frame = readDuel()
    changePhase('ready')
  } else if (phase === 'won') {
    showDuel()
    return
  }
  canvas.focus({ preventScroll: true })
}
function togglePause() {
  if (phase === 'playing') {
    changePhase('paused')
    $('go').focus({ preventScroll: true })
  } else if (phase === 'paused') proceed()
}
function steer(event) {
  const rect = canvas.getBoundingClientRect()
  aim = {
    x: Math.min(960, Math.max(0, ((event.clientX - rect.left) * 960) / rect.width)),
    y: Math.min(540, Math.max(0, ((event.clientY - rect.top) * 540) / rect.height)),
  }
}
canvas.addEventListener('pointerdown', (event) => {
  if (mode !== 'duel' || event.button !== 0 || activePointer !== null) return
  if (phase === 'ready') changePhase('playing')
  if (phase !== 'playing') return
  canvas.focus({ preventScroll: true })
  activePointer = event.pointerId
  canvas.setPointerCapture(event.pointerId)
  steer(event)
})
canvas.addEventListener('pointermove', (event) => {
  if (event.pointerId === activePointer) steer(event)
})
for (const name of ['pointerup', 'pointercancel', 'lostpointercapture'])
  canvas.addEventListener(name, (event) => {
    if (event.pointerId === activePointer) {
      aim = null
      activePointer = null
    }
  })
function action(type) {
  if (mode !== 'duel' || phase !== 'playing') return
  if (type === 'snap' && !$('snap').disabled) snap = true
  if (type === 'peg' && !$('peg').disabled) peg = true
}
for (const kind of ['snap', 'peg']) {
  $(kind).addEventListener('pointerdown', (event) => {
    if (event.button === 0) {
      event.preventDefault()
      action(kind)
    }
  })
  $(kind).addEventListener('click', (event) => {
    if (event.detail === 0) action(kind)
  })
}
function populationKey(event) {
  if (!engine || rules.open || film.open || document.hidden || event.defaultPrevented || event.repeat || event.isComposing) return
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
  const target = event.target
  if (target !== generationNumber && (target.isContentEditable || target.closest?.('input,textarea,select,[role="textbox"]'))) return
  const key = event.key.toLowerCase()
  if (key === 'escape') {
    if (!generationEntry.hidden) cancelGenerationEntry()
    else if (generationRun) stopGenerationRun()
    else if (focusIndex !== null) showCourts()
    else return
  } else if (!generationEntry.hidden) return
  else if (key === 'g') openGenerationEntry()
  else if (key === 'e') nextGeneration()
  else if (key === 'n') {
    if (generationRun) stopGenerationRun()
    setPopulationSpeed(1)
  } else return
  event.preventDefault()
}
window.addEventListener('keydown', (event) => {
  if (mode === 'population') {
    populationKey(event)
    return
  }
  if (mode !== 'duel' || rules.open || event.altKey || event.ctrlKey || event.metaKey) return
  if (!moveKeys.includes(event.code) && !duelKeys.includes(event.code)) return
  if (event.target.tagName === 'BUTTON' && ['Enter', 'Space'].includes(event.code)) return
  event.preventDefault()
  if (event.repeat) return
  if (event.code === 'KeyP' || event.code === 'Escape') togglePause()
  else if (event.code === 'Enter') proceed()
  else if (moveKeys.includes(event.code)) {
    if (phase === 'ready') changePhase('playing')
    if (phase === 'playing') keys.add(event.code)
  } else action(event.code === 'Space' ? 'snap' : 'peg')
})
window.addEventListener('keyup', (event) => keys.delete(event.code))
window.addEventListener('blur', () => {
  if (mode === 'duel' && phase === 'playing') changePhase('paused')
})
document.addEventListener('visibilitychange', () => {
  resetPopulationTiming()
  if (document.hidden && mode === 'duel' && phase === 'playing') changePhase('paused')
})
$('challenge').onclick = showDuel
$('return').onclick = showPopulation
$('go').onclick = proceed
$('restart').onclick = showDuel
$('pause').onclick = togglePause
$('help').onclick = () => {
  if (mode === 'duel' && phase === 'playing') changePhase('paused')
  resetPopulationTiming()
  rules.showModal()
}
$('close').onclick = () => rules.close()
rules.onclose = () => {
  resetPopulationTiming()
  if (mode === 'duel' && phase === 'paused') $('go').focus({ preventScroll: true })
  if (mode === 'duel' && phase === 'ready') canvas.focus({ preventScroll: true })
}
$('sound').disabled = !window.AudioContext
$('sound').onclick = (event) => {
  if (event.detail && (phase === 'ready' || phase === 'playing')) canvas.focus({ preventScroll: true })
  if (!window.AudioContext) return
  if (!audio) audio = new window.AudioContext()
  muted = !muted
  if (!muted) {
    audio.resume()
    sound(650, 0.13, 1.7)
  }
  label($('sound'), muted ? 'Sound off' : 'Sound on')
  $('sound').setAttribute('aria-pressed', String(!muted))
}
function stepDuel() {
  const k = (a, b) => Number(keys.has(a) || keys.has(b))
  let dx = k('KeyD', 'ArrowRight') - k('KeyA', 'ArrowLeft'),
    dy = k('KeyS', 'ArrowDown') - k('KeyW', 'ArrowUp')
  const before = frame.ropes[0]
  if (!dx && !dy && aim) {
    dx = aim.x - before.pts[0].x
    dy = aim.y - before.pts[0].y
    const dist = Math.max(28, hypot(dx, dy))
    dx /= dist
    dy /= dist
  }
  engine.advance(dx, dy, snap, peg)
  snap = false
  peg = false
  frame = readDuel()
  const me = frame.ropes[0]
  if (me.hook && !before.hook) sound(540, 0.16, 1.65)
  if (me.brace && !before.brace) sound(205, 0.12, 0.52)
  if (me.burst && !before.burst) sound(600, 0.21, 0.15)
  if (me.stun && !before.stun) sound(150, 0.19, 0.53)
  if (frame.goal !== -1) {
    sound(frame.goal === 0 ? 420 : 270, 0.55, frame.goal === 0 ? 2.5 : 0.4)
    changePhase(frame.scores[frame.goal] >= 3 ? 'won' : 'point')
    $('go').focus({ preventScroll: true })
  }
}
const film = $('film')
const past = courtContext($('past'))
let playback
function beginReplay(side) {
  const generation = Number($('season').value)
  if (!engine.replay(generation, side)) return
  playback = { side, generation, paused: false, done: false, ticks: 0 }
  resetPopulationTiming()
  label($('film-title'), 'Generation ' + generation + ' · ' + teamName(side) + ' champion')
  label($('film-pause'), 'Pause')
  if (!film.open) film.showModal()
  watchReplay(0)
}
function watchReplay(delta) {
  if (playback.paused || playback.done || document.hidden) return
  playback.ticks += delta / tickMs
  const count = Math.floor(playback.ticks)
  playback.ticks -= count
  const d = copyFloats(engine.roll(count), 141)
  const m = decode(d)
  playback.done = d[140] === 1
  drawCourt(past, m, performance.now(), 'featured')
  label($('film-blue-score'), String(m.scores[0]))
  label($('film-red-score'), String(m.scores[1]))
  label($('film-time'), clockText(m.tick))
  label(
    $('film-info'),
    m.genes +
      ' genes  ·  ' +
      d[139].toFixed(2) +
      ' fitness' +
      (playback.done ? '  ·  ' + outcome(m.goal, true) : ''),
  )
  if (playback.done) label($('film-pause'), 'Replay')
}
$('replay-blue').onclick = () => beginReplay(0)
$('replay-red').onclick = () => beginReplay(1)
$('film-end').onclick = () => film.close()
film.onclose = () => {
  resetPopulationTiming()
  playback = null
}
$('film-pause').onclick = () => {
  if (playback.done) {
    beginReplay(playback.side)
    return
  }
  playback.paused = !playback.paused
  label($('film-pause'), playback.paused ? 'Play' : 'Pause')
}
function loop(now) {
  const delta = previous === null ? 0 : Math.min(100, Math.max(0, now - previous))
  previous = now
  if (film.open) watchReplay(delta)
  else if (mode === 'population') {
    const visible = generationEntry.hidden && !rules.open && !document.hidden
    const seeking = visible && generationRun !== null
    const running = visible && !populationPaused
    if (seeking) advanceGenerationRun()
    else if (running) advancePopulation(delta)
    if (populationDirty || ((seeking || running) && now - lastPopulationPaint >= (seeking ? 80 : 32))) paintPopulation(now)
  } else if (!document.hidden && !rules.open) {
    if (phase === 'playing') {
      duelElapsed += delta
      while (duelElapsed >= tickMs && phase === 'playing') {
        duelElapsed -= tickMs
        stepDuel()
      }
      duelHud()
    }
    drawCourt(duelContext, frame, now, 'duel')
  }
  requestAnimationFrame(loop)
}
try {
  const bytes = Uint8Array.from(atob('{{WASM}}'), (ch) => ch.charCodeAt(0))
  engine = new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports
  const seed = new URLSearchParams(location.hash.slice(1)).get('seed')
  const initial =
    seed !== null && /^\d+$/.test(seed) ? Number(seed) >>> 0 : crypto.getRandomValues(new Uint32Array(1))[0]
  engine.start(initial)
  label($('seed'), 'Seed ' + initial + '.')
  stadium()
  paintPopulation(performance.now())
  $('load-state').hidden = true
  $('population').hidden = false
  $('challenge').disabled = false
  requestAnimationFrame(loop)
} catch (err) {
  label($('load-state'), 'Knotball could not start WebAssembly. Open the built Knotball.html in a browser.')
  console.error(err)
}
