import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tour } from '../../scripts/docs-tour'
import { reference } from '../../scripts/docs-references'
import { effects } from '../../web/src/effects'
import { designs } from '../../web/src/fxDesign'
import { display, finishes } from '../../web/src/fxDisplay'

const repo = 'https://github.com/arai-engineering/xr-mix'
const manual = 'https://www.recordcase.de/media/pdf/4f/22/83/Behringer-X-AIR-XR16-User-Manual-EN.pdf#page=35'
const product = 'https://media.djmania.net/manuales/pdf/Manual_Behringer_X_AIR_XR16.pdf#page=5'
const esc = (s: string) => s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const pad = (n: number) => String(n).padStart(2, '0')
const mode = { single:'Single bank', stereo:'Stereo', dual:'Dual', 'mid-side':'Mid / Side' }
const views = tour.map((item, i) => ({ ...item, href: i ? item.slug + '.html' : 'index.html' }))
const fx = effects.map(({name, family, params}, id) => ({
  id, family, params, title:name, section:finishes[family].label, color:finishes[family].color,
  slug: 'fx-' + pad(id), href: `fx-${pad(id)}.html`, design:designs[id], ...reference(id)
}))
type Entry = typeof views[number] | typeof fx[number]
const icons: Record<string,string> = {
  Mixer:'M5 3v6m0 4v8M2 9h6m4-6v10m0 4v4m-3-8h6m4-10v4m0 4v10m-3-14h6',
  Channel:'M3 10v4m4-8v12m5-15v18m5-14v10m4-7v4',
  Analyzer:'M4 20v-6m5 6V5m6 15V9m5 11V3',
  Insights:'M3 19V5m0 14h18M6 14l4-5 4 3 6-7m-5 0h5v5',
  Routing:'M7 6h10a3 3 0 0 1 0 6H7a3 3 0 0 0 0 6h10M7 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0m14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  Effects:'M3 4h18v7H3zM3 14h18v6H3zM6 7.5h2M6 17h2m9-9.5h.2M17 17h.2',
  Scenes:'M4 3h12l4 4v14H4zM8 3v6h7V3M8 21v-7h8v7',
  USB:'M4 20 19 5m-4 0h4v4M9 15V8m4 3h6m-15 9h.1',
  Agents:'M4 8h16v12H4zM12 8V4H9M9 13v2m6-2v2M2 12v4m20-4v4',
  Settings:'M3 7h3m6 0h9M3 17h9m6 0h3M12 7a3 3 0 1 1-6 0 3 3 0 1 1 6 0m6 10a3 3 0 1 1-6 0 3 3 0 1 1 6 0',
  Monitor:'M3 16v-4a9 9 0 0 1 18 0v4M3 13h5v7H5a2 2 0 0 1-2-2zm18 0h-5v7h3a2 2 0 0 0 2-2z',
  search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  open:'M6 18 18 6M8 6h10v10', next:'m9 6 6 6-6 6', prev:'m15 6-6 6 6 6',
  expand:'M9 4H4v5m11-5h5v5M9 20H4v-5m11 5h5v-5', close:'M6 6l12 12M6 18 18 6',
  menu:'M3 6h18M3 12h18M3 18h18'
}
const icon = (id: string) => `<svg aria-hidden="true" viewBox="0 0 24 24"><path d="${icons[id]}"/></svg>`

function sidebar(list: Entry[], current: Entry) {
  const links = Array.from(new Set(list.map(e => e.section)), section => {
    const group = list.filter(e => e.section === section)
    const mark = 'color' in group[0] ? `<i style="--ink:${group[0].color}"></i>` : icon(section)
    return `<details ${section === current.section ? 'open' : ''}>
      <summary>${mark}${esc(section)}${icon('next')}</summary>
      ${group.map(e => `<a href="${e.href}" ${e === current ? 'aria-current="page"' : ''}>
        ${'id' in e ? `<code>${pad(e.id)}</code>` : ''}${esc(e.title)}</a>`).join('')}
    </details>`
  })
  return `<nav id="chapters" aria-label="Chapters">
    <strong>${'id' in current ? '<a href="catalog.html">All algorithms</a>' : 'Console tour'}</strong>
    ${links.join('')}
    <div class="more"><strong>Resources</strong>
      <a href="${repo}#download-and-try-xr-mix">Get started ${icon('open')}</a>
      <a href="${repo}/blob/main/docs/studio.md">Studio setup ${icon('open')}</a>
      <a href="${repo}/blob/main/docs/mcp.md">MCP tools ${icon('open')}</a>
    </div>
  </nav>`
}

function documentPage(title: string, description: string, body: string, current?: Entry) {
  const catalog = !current || 'id' in current
  return `<!doctype html>
<html lang="en"><head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(title)} · XR Mix manual</title>
<meta name="description" content="${esc(description)}">
<link rel="icon" href="wave.svg">
<link rel="stylesheet" href="manual.css">
<script defer src="manual.js"></script>
</head><body>
<a class="skip" href="#content">Skip to content</a>
<header><div class="bar">
  <a class="brand" href="index.html"><img src="wave.svg" width="32" height="32" alt="">XR<span> MIX</span></a>
  <nav aria-label="Manual">
    <a href="index.html" ${!catalog ? 'aria-current="true"' : ''}>${icon('Mixer')}Console tour</a>
    <a href="catalog.html" ${catalog ? 'aria-current="true"' : ''}>${icon('Effects')}FX catalog</a>
  </nav>
  <button class="find" aria-label="Search manual">${icon('search')}<span>Search manual</span><kbd>/</kbd></button>
  <a class="repo" href="${repo}">GitHub ${icon('open')}</a>
</div></header>
<div class="layout ${current ? '' : 'wide'}">
${current ? `<button class="browse" aria-controls="chapters" aria-expanded="false">${icon('menu')}Browse ${catalog ? 'algorithms' : 'chapters'}</button>
${sidebar(catalog ? fx : views, current)}` : ''}
<main id="content">${body}
  <footer>
    <span>XR Mix · Simulator screenshots with example settings</span>
    <span><a href="LICENSE.txt">License</a> · <a href="Inter.txt">Inter</a> · <a href="IBM-Plex-Mono.txt">IBM Plex Mono</a> · <a href="Lucide.txt">Lucide</a></span>
  </footer>
</main></div>
<dialog id="search" aria-label="Search manual">
  <div>${icon('search')}<input type="search" placeholder="Find a screen, algorithm or device" aria-label="Search terms">
  <button aria-label="Close search">${icon('close')}</button></div><nav aria-label="Results"></nav>
</dialog>
<dialog id="image" aria-label="Screenshot">
  <div><button class="zoom">Actual size</button><button aria-label="Close screenshot">${icon('close')}</button></div>
  <div class="canvas"><img alt=""></div>
</dialog>
</body></html>`
}

function pageNav(list: Entry[], entry: Entry) {
  const index = list.indexOf(entry)
  const link = (i: number, dir: string) => list[i]
    ? `<a href="${list[i].href}" aria-label="${dir === 'prev' ? 'Previous' : 'Next'} · ${esc(list[i].title)}">${icon(dir)}</a>`
    : `<span>${icon(dir)}</span>`
  return `<div class="trail">
    ${'id' in entry ? '<a href="catalog.html">FX catalog</a>' : '<a href="index.html">Console tour</a>'}
    ${icon('next')}<span>${esc(entry.section)}</span>
    <nav aria-label="Page navigation">${'id' in entry ? '' : `<code>${pad(index + 1)} / ${list.length}</code>`}${link(index - 1,'prev')}${link(index + 1,'next')}</nav>
  </div>`
}

function screenshot(entry: Entry) {
  const path = `screens/${entry.slug}.png`
  return `<figure><a class="screen" href="${path}" aria-label="Enlarge ${esc(entry.title)} screenshot">
    <img src="${path}" alt="XR Mix · ${esc(entry.section)} · ${esc(entry.title)}">
    <span>${icon('expand')}</span></a></figure>`
}

function tourPage(view: typeof views[number]) {
  const body = `${pageNav(views, view)}
    <h1>${esc(view.title)}</h1>
    <p class="lead">${esc(view.summary)}</p>
    <div class="${view.slug.endsWith('-phone') ? 'portrait' : ''}">
      ${screenshot(view)}
      <section><h2>Using this view</h2>
      <ul>${view.tips.map(tip => `<li>${esc(tip)}</li>`).join('')}</ul>
      ${view.slug === 'fx-rack' ? `<a class="jump" href="catalog.html">Explore all ${fx.length} algorithms ${icon('next')}</a>` : ''}
      </section>
    </div>`
  return documentPage(view.title, view.summary, body, view)
}

function fxPage(item: typeof fx[number]) {
  const { id, design, title, note, params, kind, device } = item
  const rows = params.map((p, index) => {
    const values = p.options?.join(' · ') ?? `${display(p,0)} to ${display(p,1)}`
    return `<tr><td><code>${pad(index+1)}</code></td><th scope="row">${esc(p.label)}</th><td>${esc(p.group)}</td>
      <td>${esc(values)}${p.steps ? `<small>${p.steps} steps${p.log ? ' · logarithmic' : ''}</small>` : ''}</td></tr>`
  })
  const variants = fx.filter(other => other.design.archetype === design.archetype && other !== item)
  const body = `${pageNav(fx,item)}
    <h1>${esc(title)}</h1>
    <div class="facts"><code style="--ink:${item.color}">Algorithm ${pad(id)}</code>
      <span>${mode[design.mode]}</span><span>${params.length} parameters</span></div>
    ${screenshot(item)}
    <p class="lead">${esc(note)}</p>
    <div class="reference"><strong><a href="devices.html?q=${encodeURIComponent(device)}">${esc(device)} ${icon('next')}</a></strong> · ${kind}
      <p>${kind === 'Functional equivalent' ? 'This comparison describes similar controls or processing. The manufacturer has not identified it as the model for this algorithm.' :
      'X AIR or XR16 literature identifies this inspiration. The comparison does not imply an exact emulation or endorsement.'}</p>
    </div>
    ${variants.length ? `<div class="variants">Same panel layout ${variants.map(v => `<a href="${v.href}">${pad(v.id)} · ${esc(v.title)}</a>`).join('')}</div>` : ''}
    <h2>Parameter reference</h2>
    <p>For slot N, <code>/fx/N/type</code> is ${id}. The numbers below are the final part of <code>/fx/N/par/01</code>. Choices start at zero. Continuous values use a 0–1 scale on the wire. Display units and steps can vary with firmware.</p>
    ${id === 42 || id === 48 ? `<p class="warning">XR Mix expects ${params.length} controls for ${esc(title)}. If the mixer reports a longer layout, editing is disabled for this slot.</p>` : ''}
    <table><thead><tr><th>#</th><th>Control</th><th>Group</th><th>Range or choices</th></tr></thead>
      <tbody>${rows.join('')}</tbody></table>`
  return documentPage(title, note, body, item)
}

function catalogPage(devices: boolean) {
  const title = 'FX catalog'
  const description = `Explore all ${fx.length} algorithms in the four-slot rack. Choose a panel for its controls, ranges and reference device.`
  const filter = (e: typeof fx[number]) => `data-id="${e.id}" data-family="${e.family}"`
  const cards = fx.map(e => `<a class="card" ${filter(e)} href="${e.href}" style="--ink:${e.color}">
    <div><img ${e.id < 6 ? '' : 'loading="lazy"'} src="screens/${e.slug}.png" alt=""></div>
    <div class="label"><code>${pad(e.id)}</code>${esc(e.section)}<span>${mode[e.design.mode]}</span></div>
    <h2>${esc(e.title)}</h2><p>${esc(e.device)}</p></a>`)
  const groups = Array.from(new Set(fx.map(e => e.device))).sort((a,b) => a.localeCompare(b))
  const rows = groups.map(device => `<section class="device"><h2>${esc(device)}</h2>
    <div>${fx.filter(e => e.device === device).map(e => `<a ${filter(e)} href="${e.href}" style="--ink:${e.color}">
      <code>${pad(e.id)}</code>${esc(e.title)} <small>${e.kind}</small>${icon('next')}</a>`).join('')}</div>
    </section>`)
  const body = `<div class="intro"><div>
    <h1>${title}</h1>
    <p class="lead">${description} <a href="fx-rack.html">Rack overview ${icon('next')}</a></p></div>
    <nav aria-label="Catalog view">
    <a href="catalog.html" ${devices ? '' : 'aria-current="page"'}>Algorithms</a>
    <a href="devices.html" ${devices ? 'aria-current="page"' : ''}>By device</a></nav></div>
    <div class="filters">
      <label>${icon('search')}<input type="search" aria-label="Filter algorithms" placeholder="Search algorithm, ID or device"></label>
      <select aria-label="Category"><option value="">All categories</option>
      ${Object.entries(finishes).map(([key,f]) => `<option value="${key}">${f.label}</option>`).join('')}</select>
      <output>${fx.length} algorithms</output>
    </div>
    <p class="empty" hidden>No matches. Try another name or category.</p>
    ${devices ? `<p class="explain">A <strong>documented inspiration</strong> appears in the <a href="${manual}">X AIR manual, pp. 35–42 ${icon('open')}</a> or the <a href="${product}">XR16 product information, pp. 5–12 ${icon('open')}</a>. A <strong>functional equivalent</strong> is a comparison based on similar controls. Open an algorithm to check the scope of each comparison.</p>
      ${rows.join('')}` : `<div class="cards">${cards.join('')}</div>`}
    <p class="explain">Equipment names are reference points. XR Mix is independent of the manufacturers. References imply no endorsement or exact emulation. The mixer performs the audio processing.</p>`
  return documentPage(devices ? 'FX by device' : title, description, body)
}

export function render(output: string) {
  const write = (file: string, text: string) => writeFileSync(join(output, file), text)
  const copy = (from: string, to: string) => copyFileSync(from, join(output, to))
  copy('docs/site/manual.css', 'manual.css')
  copy('docs/site/wave.svg', 'wave.svg')
  copy('docs/terminal.png', 'screens/terminal.png')
  copy('web/node_modules/@fontsource-variable/inter/files/inter-latin-wght-normal.woff2', 'inter.woff2')
  copy('web/node_modules/@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-500-normal.woff2', 'mono.woff2')
  copy('LICENSE', 'LICENSE.txt')
  for (const notice of ['Inter.txt', 'IBM-Plex-Mono.txt', 'Lucide.txt']) copy('web/public/licenses/' + notice, notice)

  const search = [...views,...fx].map(e => ({
    title:e.title, href:e.href, section:e.section,
    ...('id' in e ? { id:e.id, device:e.device, keywords:[e.note,mode[e.design.mode],e.kind].join(' ') }
      : { keywords:[e.summary, ...e.tips].join(' ') })
  }))
  write('manual.js', `const entries = ${JSON.stringify(search)}\n` + readFileSync('docs/site/manual.js', 'utf8'))
  write('catalog.html', catalogPage(false))
  write('devices.html', catalogPage(true))
  for (const view of views) write(view.href, tourPage(view))
  for (const item of fx) write(item.href, fxPage(item))
}
