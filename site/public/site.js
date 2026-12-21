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
  const tabs = all('.tabs button')
  let models
  function show(i) {
    tabs.forEach((b,j) => b.setAttribute('aria-pressed', i === j))
    if (!models) return
    const key = i ? 'vdec' : 'tpc'
    const rows = models.filter(row => row[key])
    if (!rows.length) {
      results.textContent = 'No reports for this spare yet.'
      return
    }
    const table = document.createElement('table')
    table.setAttribute('aria-label',tabs[i].textContent+' reports')
    const head = table.createTHead().insertRow()
    for (const label of ['Board model', 'In use', 'Not in use']) {
      const th = document.createElement('th')
      th.scope = 'col'
      th.textContent = label
      head.append(th)
    }
    const body = table.createTBody()
    for (const item of rows) {
      const row = body.insertRow()
      const label = document.createElement('th')
      label.scope = 'row'
      label.textContent = item.model
      row.append(label)
      for (const value of [item[key].yes,item[key].no]) row.insertCell().textContent = value.toLocaleString()
    }
    results.replaceChildren(table)
  }
  tabs.forEach((button, i) => button.onclick = () => show(i))
  fetch('/api/v1/stats',{credentials:'omit'}).then(r => {
    if(!r.ok) throw new Error()
    return r.json()
  }).then(data => {
    models = data.models
    show(tabs.findIndex(b => b.getAttribute('aria-pressed') === 'true'))
  }).catch(() => { results.textContent = 'Reports are temporarily unavailable. Reload to try again.' })
}
