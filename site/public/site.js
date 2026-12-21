'use strict'
const $ = s => document.querySelector(s)
const all = s => [...document.querySelectorAll(s)]
if ($('#capture')) {
  const controls = all('.feature button')
  const choose = (button, scroll) => {
    controls.forEach(b => b.setAttribute('aria-pressed', b === button))
    $('#capture').src = $('#expand').href = button.dataset.src
    $('#capture').alt = button.textContent.trim()
    if (scroll || matchMedia('(max-width:800px)').matches) $('#features').scrollIntoView()
  }
  controls.forEach(button => button.onclick = () => choose(button, false))
  const dialog = $('dialog')
  $('#expand').onclick = e => {
    if (!dialog.showModal || e.ctrlKey || e.metaKey) return
    e.preventDefault()
    $('dialog img').src = $('#capture').src
    $('dialog img').alt = $('#capture').alt
    dialog.showModal()
    dialog.scrollTop = 0
  }
  dialog.onclick = e => { if (e.target === dialog) dialog.close() }
  $('nav a[href="/#screenshots"]').onclick = e => { e.preventDefault(); $('#expand').click() }
}
if ($('#results')) {
  const results = $('#results')
  const el = (tag, text, cls) => {
    const node = document.createElement(tag)
    if (text !== undefined) node.textContent = text
    if (cls) node.className = cls
    return node
  }
  const num = n => n.toLocaleString()
  const range = c => c.low === c.high ? num(c.low) : num(c.low) + '–' + num(c.high)
  const sum = (list, f) => list.reduce((n, item) => n + f(item), 0)
  const none = {yes:0, no:0, unknown:0}
  // TPC and decoder answers are stored separately, so a unit using both spares
  // looks the same as two units using one each. Work out the possible range.
  const binned = m => ({
    low: Math.max(m.tpc.yes, m.vdec.yes),
    high: Math.min(m.total, m.tpc.yes + m.vdec.yes),
    total: m.total
  })
  const bar = c => {
    const track = el('div', undefined, 'bar')
    track.setAttribute('aria-hidden', 'true')
    for (const [cls, n] of [['sure', c.low], ['maybe', c.high - c.low]]) {
      const part = el('i', undefined, cls)
      part.style.width = (c.total ? n / c.total * 100 : 0) + '%'
      track.append(part)
    }
    return track
  }
  const known = c => ({low:c.yes, high:c.yes, total:c.yes + c.no})
  const ratio = c => c.total ? range(c) + ' of ' + num(c.total) : 'Unknown'

  function show(models) {
    models = models.map(m => {
      const tpc = m.tpc || none, vdec = m.vdec || none
      return {model:m.model, tpc, vdec, total:Math.max(...[tpc, vdec].map(c => c.yes + c.no + c.unknown))}
    })
    const rows = models.map(m => ({...m, binned:binned(m)}))
    const all = {
      low: sum(rows, m => m.binned.low),
      high: sum(rows, m => m.binned.high),
      total: sum(rows, m => m.total)
    }
    if (!all.total) {
      results.textContent = 'No reports yet.'
      return
    }
    const total = el('p', undefined, 'total')
    total.append(el('strong', range(all)), ' ', el('span', 'of ' + num(all.total) + ' reported units ' + (all.high === 1 ? 'is' : 'are') + ' binned'))
    const out = [total, bar(all)]
    if (all.low !== all.high) out.push(el('p', 'It’s a range because TPC and decoder answers are counted separately. A unit using both spares can’t be told apart from two units using one each.', 'note'))

    out.push(el('h2', 'Which cores were replaced'))
    const kinds = el('div', undefined, 'kinds')
    for (const [key, name] of [['tpc', 'TPC'], ['vdec', 'Video decoder']]) {
      const c = {yes:sum(rows, m => m[key].yes), no:sum(rows, m => m[key].no)}
      const unknown = sum(rows, m => m[key].unknown)
      const box = el('div')
      box.append(el('h3', name), el('p', ratio(known(c)) + (unknown ? ', plus ' + num(unknown) + ' unknown' : '')), bar(known(c)))
      kinds.append(box)
    }
    out.push(kinds, el('h2', 'By board model'))

    const table = el('table')
    const head = table.createTHead().insertRow()
    for (const label of ['Board model', 'Binned', 'TPC', 'Decoder']) {
      const th = el('th', label)
      th.scope = 'col'
      head.append(th)
    }
    const body = table.createTBody()
    for (const m of rows) {
      const row = body.insertRow()
      const label = el('th', m.model)
      label.scope = 'row'
      row.append(label)
      for (const c of [m.binned, known(m.tpc), known(m.vdec)]) row.insertCell().textContent = ratio(c)
    }
    out.push(table)
    results.replaceChildren(...out)
  }
  fetch('/api/v1/stats',{credentials:'omit'}).then(r => {
    if(!r.ok) throw new Error()
    return r.json()
  }).then(data => show(data.models))
    .catch(() => { results.textContent = 'Reports are temporarily unavailable. Reload to try again.' })
}
