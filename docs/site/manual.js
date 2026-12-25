// The generated file starts with the search entries for this build.
const $ = selector => document.querySelector(selector)
const clean = text => text.toLowerCase().replace(/[\s‐‑–-]+/g, '')
function match(entry, query, fullText = false) {
  if (!query) return true
  const numeric = query.match(/^(?:#|id\s*|fx\s*)?(\d{1,2})$/i)
  if (numeric) return entry.id === Number(numeric[1])
  const text = clean([entry.title, entry.device, entry.section, fullText && entry.keywords].join(' '))
  return query.split(/\s+/).every(word => text.includes(clean(word)))
}

const browse = $('.browse')
browse?.addEventListener('click', () => {
  browse.setAttribute('aria-expanded', String(browse.getAttribute('aria-expanded') !== 'true'))
})

const search = $('#search')
const field = $('#search input')
const results = $('#search nav')
function updateSearch() {
  results.replaceChildren()
  const query = field.value.trim()
  const hits = entries.filter(e => match(e, query, true))
  const rank = e => clean(e.title).startsWith(clean(query)) ? 0 : match(e, query) ? 1 : 2
  hits.sort((a,b) => rank(a) - rank(b))
  for (const e of hits) {
    const link = document.createElement('a')
    link.href = e.href
    link.textContent = e.title
    const detail = document.createElement('small')
    detail.textContent = e.device ? `FX ${e.id} · ${e.device}` : e.section
    link.append(detail)
    results.append(link)
  }
  if (!hits.length) results.textContent = 'No matching screens or algorithms.'
  results.scrollTop = 0
}

function openSearch() {
  field.value = ''
  updateSearch()
  search.showModal()
  field.focus()
}
$('.find').onclick = openSearch
field.oninput = updateSearch
document.addEventListener('keydown', event => {
  if ($('dialog[open]') || event.target.matches('input,select')) return
  if (event.key === '/' || ((event.metaKey || event.ctrlKey) && event.key === 'k')) {
    event.preventDefault()
    openSearch()
  }
})
search.onkeydown = event => {
  const links = [field, ...results.children]
  const index = links.indexOf(event.target)
  if (index < 0) return
  if (event.key === 'Enter' && !index) results.firstElementChild?.click()
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    links[index + (event.key === 'ArrowDown' ? 1 : -1)]?.focus()
  }
}

for (const modal of document.querySelectorAll('dialog')) {
  modal.querySelector('button:last-child').onclick = () => modal.close()
  modal.onclick = event => { if (event.target === modal) modal.close() }
}
const image = $('#image')
const canvas = $('.canvas')
const zoom = $('.zoom')
const screenLink = $('.screen')
function actualSize(on) {
  canvas.classList.toggle('actual', on)
  zoom.textContent = on ? 'Fit to window' : 'Actual size'
  canvas.scrollTo(0,0)
}
zoom.onclick = () => actualSize(!canvas.classList.contains('actual'))
if (screenLink) screenLink.onclick = event => {
  if (event.metaKey || event.ctrlKey || event.shiftKey) return
  event.preventDefault()
  const preview = canvas.querySelector('img')
  preview.src = screenLink.href
  preview.alt = screenLink.querySelector('img').alt
  actualSize(false)
  image.showModal()
}

const query = $('.filters input')
if (query) {
  const category = $('.filters select')
  const links = document.querySelectorAll('[data-id]')
  const algorithms = entries.filter(e => e.id !== undefined)
  function filter() {
    let count = 0
    for (const link of links) {
      const current = algorithms[Number(link.dataset.id)]
      link.hidden = (category.value && link.dataset.family !== category.value) || !match(current, query.value.trim())
      if (!link.hidden) count++
    }
    for (const row of document.querySelectorAll('.device')) row.hidden = !row.querySelector('a:not([hidden])')
    $('output').textContent = count + (count === 1 ? ' algorithm' : ' algorithms')
    $('.empty').hidden = count > 0
    const params = new URLSearchParams()
    if (query.value) params.set('q', query.value)
    if (category.value) params.set('family', category.value)
    const suffix = params.size ? '?' + params : ''
    for (const link of document.querySelectorAll('.intro nav a')) link.search = suffix
    if (location.search !== suffix && location.protocol !== 'file:') history.replaceState(null, '', location.pathname + suffix)
  }
  const params = new URLSearchParams(location.search)
  query.value = params.get('q') || ''
  category.value = params.get('family') || ''
  if (category.selectedIndex < 0) category.selectedIndex = 0
  category.onchange = filter
  query.oninput = filter
  filter()
}
