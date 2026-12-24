'use strict'
const $ = (q, from = document) => from.querySelector(q)
const all = (q, from = document) => [...from.querySelectorAll(q)]
const esc = s => s.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])
const LINK = '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M8.500 11.500a3.500 3.500 0 0 0 5 0l3-3a3.500 3.500 0 0 0-5-5l-1 1M11.500 8.500a3.500 3.500 0 0 0-5 0l-3 3a3.500 3.500 0 0 0 5 5l1-1"/></svg>'

// ---- colours of scripts ----

// Gives the colored code from `i` on; `end` is the sign that ends it: `%` in a text or name, `}` for a name.
const WORDS = /^(on|at|every|command|function|options|variables|aliases|trigger|if|else|then|loop|for|while|do|all|any|wait|stop|exit|continue|return|chance|set|add|remove|delete|clear|give|send|broadcast|message|cancel|teleport|make|create|spawn|play|push|kill|heal|damage|drop|log|open|close|apply|launch|draw|strike|kick|ban|show|hide|execute|run|format)\b/
function paint(code) {
	let i = 0
	const span = (kind, s) => `<span class="${kind}">${s}</span>`
	function text() {
		let out = '"'
		for (i++; i < code.length;) {
			const c = code[i]
			if (code.startsWith('""', i) || code.startsWith('%%', i)) out += esc(code.slice(i, i += 2))
			else if (c === '"') { i++; return span('s', out + '"') }
			else if (c === '\n') break
			else if (c === '%') { i++; out += span('x', '%' + inner('%') + '%'); i++ }
			else if (/^&[0-9a-fk-or]/.test(code.slice(i, i + 2))) out += span('f', '&amp;' + code[i + 1]), i += 2
			else out += esc(c), i++
		}
		return span('s', out)
	}
	function name() {
		let out = '{'
		for (i++; i < code.length;) {
			const c = code[i]
			if (c === '}') { i++; return span('v', out + '}') }
			if (c === '\n') break
			if (c === '%') { i++; out += span('x', '%' + inner('%') + '%'); i++ }
			else out += esc(c), i++
		}
		return span('v', out)
	}
	function inner(end) {
		let out = '', start = !end
		while (i < code.length && code[i] !== end) {
			const c = code[i], rest = code.slice(i, i + 40)
			let m
			if (end && c === '\n') { i--; break }
			if (c === '"') out += text()
			else if (c === '{') out += name()
			else if (!end && c === '#') { const to = (code.indexOf('\n', i) + 1 || code.length + 1) - 1; out += span('c', esc(code.slice(i, to))); i = to }
			else if (start && (m = WORDS.exec(rest))) out += span('k', m[0]), i += m[0].length
			else if ((m = /^\d+(\.\d+)?/.exec(rest)) && !/[\w-]/.test(code[i - 1] ?? ' ')) out += span('n', m[0]), i += m[0].length
			else if ((m = /^[A-Za-z_]+/.exec(rest))) out += m[0], i += m[0].length
			else out += esc(c), i++
			start = !end && (c === '\n' || start && /\s/.test(c))
		}
		return out
	}
	return inner('')
}
function paintPattern(p) {
	const types = window.TYPES
	return esc(p).split(/(%[^%]+%|&lt;.*?&gt;|[[\]()|])/).map(part => {
		if (/^[[\]()|]$/.test(part)) return `<i>${part}</i>`
		if (part.startsWith('&lt;')) return `<u>${part}</u>`
		if (!/^%.+%$/.test(part)) return part
		if (!types) return `<u>${part}</u>`
		const names = part.slice(1, -1).split('/')
		if (!names.every(n => types[n])) return part
		return '%' + names.map(n => `<a href="#type-${types[n].replaceAll(' ', '-')}">${n}</a>`).join('/') + '%'
	}).join('')
}
const painted = pre => { if (!pre.dataset.painted) { pre.dataset.painted = 1; pre.innerHTML = paint(pre.textContent) } }

// ---- copying ----

const copyButton = (what, inside, name) => `<span class="copy"><button type="button" data-copy="${what}"${name ? ` aria-label="${esc(name)}"` : ''}>${inside}</button><span class="tip" role="status"></span></span>`
const timers = new WeakMap()
async function copy(button) {
	const text = button.dataset.copy === 'code'
		? $('pre', button.closest('.sk-box')).textContent
		: location.href.split('#')[0] + '#' + button.closest('.entry').id
	let ok = true
	try { await navigator.clipboard.writeText(text) } catch {
		// a page from the disk may not use the clipboard everywhere
		const area = document.createElement('textarea')
		area.value = text
		area.style = 'position:fixed;top:0;opacity:0'
		document.body.append(area)
		area.select()
		ok = document.execCommand('copy')
		area.remove()
		button.focus({ preventScroll: true })
	}
	const tip = button.nextElementSibling
	clearTimeout(timers.get(button))
	tip.textContent = ''
	button.toggleAttribute('data-copied', ok)
	requestAnimationFrame(() => { tip.textContent = ok ? 'Copied' : 'Copy failed' })
	timers.set(button, setTimeout(() => { tip.textContent = ''; button.removeAttribute('data-copied') }, 2000))
}
document.addEventListener('click', e => {
	const button = e.target.closest('[data-copy]')
	if (button) copy(button)
})

// ---- light and dark ----

const scheme = $('meta[name="color-scheme"]')
const systemDark = matchMedia('(prefers-color-scheme: dark)')
$('.theme').addEventListener('click', () => {
	const dark = scheme.content === 'light dark' ? systemDark.matches : scheme.content === 'dark'
	const next = dark ? 'light' : 'dark'
	// back to what the system wants: follow it again
	const own = systemDark.matches === (next === 'dark') ? null : next
	scheme.content = own ?? 'light dark'
	try { own ? localStorage.setItem('color-scheme', own) : localStorage.removeItem('color-scheme') } catch {}
})
addEventListener('storage', e => { if (e.key === 'color-scheme') scheme.content = e.newValue ?? 'light dark' })

// ---- the texts of Getting started ----

for (const pre of all('.text pre.sk')) {
	const box = document.createElement('div')
	box.className = 'sk-box'
	pre.replaceWith(box)
	box.append(pre)
	box.insertAdjacentHTML('beforeend', copyButton('code', 'Copy', 'Copy this script'))
}
all('.text .sk-box pre, .text code.sk').forEach(painted)
all('.text .pattern').forEach(p => { p.innerHTML = paintPattern(p.textContent) })

// ---- the list ----

if (window.SYNTAX) {
	const KINDS = { structure: 'Structures', event: 'Events', section: 'Sections', effect: 'Effects', condition: 'Conditions', expression: 'Expressions', function: 'Functions', type: 'Types' }
	const list = $('#list'), search = $('#search'), clear = $('#clear'), count = $('#count')
	const code = s => esc(s).replace(/`([^`]+)`/g, '<code>$1</code>')
	const several = (n, one) => n === 1 ? `1 ${one}` : `${n} ${one}s`

	function card(e, i) {
		const facts = []
		if (e.knows) facts.push(['In this event', e.knows.map(([name, type, set]) => `<code title="${esc(type)}">${name}</code>${set ? ' (can be changed)' : ''}`).join(', ')])
		if (e.cancel) facts.push(['Can be cancelled', 'with <code>cancel event</code>'])
		if (e.gives) facts.push(['Gives', esc(e.gives)])
		if (e.set) facts.push(['Can be changed', 'for example with <code>set</code>'])
		if (e.body) facts.push(['Can have lines below it', 'end the line with a colon'])
		return `<article class="entry ${e.kind}${i > 5 ? ' far' : ''}" id="${e.id}" aria-labelledby="${e.id}-title">
			<div class="head"><h3 id="${e.id}-title">${esc(e.title)}</h3>${copyButton('link', LINK, `Copy the link to ${e.title}`)}<span class="kind">${e.kind[0].toUpperCase() + e.kind.slice(1)}</span><button class="group-of" type="button" title="Show this category">${esc(e.group)}</button></div>
			<pre class="pattern">${e.patterns.map(p => `<span>${paintPattern(p)}</span>`).join('')}</pre>
			<p class="doc">${code(e.doc)}</p>
			${facts.length ? `<dl class="facts">${facts.map(f => `<dt>${f[0]}</dt><dd>${f[1]}</dd>`).join('')}</dl>` : ''}
			<details><summary>${several(e.examples.length, 'example')}<span class="hidden"> of ${esc(e.title)}</span></summary>${e.examples.map(([text, script], n) => `
				<div class="example"><p>${code(text)}</p><div class="sk-box"><pre class="sk" tabindex="0" aria-label="Script">${esc(script)}</pre>${copyButton('code', 'Copy', `Copy example ${n + 1} of ${e.title}`)}</div></div>`).join('')}
			</details>
		</article>`
	}

	const groups = [...new Set(SYNTAX.map(e => e.group))]
	let n = 0
	list.innerHTML = groups.map((g, i) => `<h2 class="group" data-group="${i}">${esc(g)}</h2>` + SYNTAX.filter(e => e.group === g).map(e => card(e, n++)).join('')).join('')
	const entries = SYNTAX.map(e => ({
		...e,
		card: document.getElementById(e.id),
		find: [e.title, e.patterns.join('\n'), `${e.doc} ${e.group} ${e.kind} ${(e.knows ?? []).map(k => k[0]).join(' ')}`, e.examples.flat().join('\n')].map(s => s.toLowerCase()),
		plain: e.patterns.join('\n').toLowerCase().replace(/[[\]()%]/g, '').replace(/\|/g, ' '),
	}))
	const order = [...list.children]
	const heads = all('.group', list)

	const chosen = { kind: new Set(), group: new Set() }
	const row = (value, name, cls = '') => `<li><button type="button" class="${cls}" value="${esc(value)}" aria-pressed="false">${esc(name)}<span class="n"></span></button></li>`
	$('#types').innerHTML = Object.entries(KINDS).filter(([k]) => entries.some(e => e.kind === k)).map(([k, name]) => row(k, name, k)).join('')
	$('#groups').innerHTML = groups.map(g => row(g, g)).join('')

	// How well an entry fits: the title counts more than the pattern, and that more than the text and the examples. 0 is not at all.
	function score(e, words, whole) {
		let sum = 0, deep = false
		for (const w of words) {
			const [title, pattern, doc, examples] = e.find
			if (title.startsWith(w) || title.includes(' ' + w)) sum += 60
			else if (title.includes(w)) sum += 40
			else if (pattern.includes(w) || e.plain.includes(w)) sum += 20
			else if (doc.includes(w)) sum += 8
			else if (examples.includes(w)) sum += 1, deep = true
			else return [0, false]
		}
		// for `join` the event is wanted, for `teleport` the effect
		if (e.find[0] === whole || e.find[0] === 'on ' + whole) sum += 200 + (e.kind === 'effect' ? 2 : e.kind === 'event' ? 1 : 0)
		else if (e.find[0].includes(whole)) sum += 50
		else if (e.plain.includes(whole)) sum += 30
		return [sum, deep]
	}
	function update() {
		const whole = search.value.trim().toLowerCase(), words = whole.split(/\s+/).filter(Boolean)
		const fits = { kind: {}, group: {} }
		const shown = []
		for (const e of entries) {
			const [points, deep] = words.length ? score(e, words, whole) : [1, false]
			const kind = !chosen.kind.size || chosen.kind.has(e.kind), group = !chosen.group.size || chosen.group.has(e.group)
			// the number at a filter says what it would show
			if (points && group) fits.kind[e.kind] = (fits.kind[e.kind] ?? 0) + 1
			if (points && kind) fits.group[e.group] = (fits.group[e.group] ?? 0) + 1
			const show = points > 0 && kind && group
			e.card.hidden = !show
			if (show) shown.push([points, e])
			const details = $('details', e.card)
			if (deep && show && !details.open) details.open = true, details.dataset.auto = 1
			else if (!deep && details.dataset.auto) details.open = false, delete details.dataset.auto
		}
		document.body.classList.toggle('searching', words.length > 0)
		if (words.length) list.append(...shown.sort((a, b) => b[0] - a[0]).map(s => s[1].card))
		else if (order.some((x, i) => list.children[i] !== x)) list.append(...order)
		const inGroups = new Set(shown.map(s => s[1].group))
		heads.forEach(h => { h.hidden = !inGroups.has(groups[h.dataset.group]) })
		for (const b of all('#filters button')) {
			const field = b.closest('#types') ? 'kind' : 'group', n = fits[field][b.value] ?? 0
			b.setAttribute('aria-pressed', chosen[field].has(b.value))
			b.classList.toggle('none', !n)
			$('.n', b).textContent = n
		}
		const filters = chosen.kind.size + chosen.group.size
		count.textContent = shown.length === entries.length ? `${entries.length} entries` : `${shown.length} of ${entries.length} entries`
		clear.hidden = !filters && !words.length
		$('#nothing').hidden = shown.length > 0
		$('.open-filters').textContent = filters ? `Filters (${filters} on)` : 'Filters'
	}
	function reset() {
		search.value = ''
		chosen.kind.clear()
		chosen.group.clear()
		update()
	}
	const toTop = () => { if (list.getBoundingClientRect().top < 0) scrollTo({ top: 0 }) }

	search.addEventListener('input', () => { update(); toTop() })
	search.form.addEventListener('submit', e => { e.preventDefault(); search.blur() })
	clear.addEventListener('click', () => { reset(); search.focus() })
	$('#filters').addEventListener('click', e => {
		const b = e.target.closest('button')
		if (!b) return
		const set = chosen[b.closest('#types') ? 'kind' : 'group']
		if (!set.delete(b.value)) set.add(b.value)
		update()
		toTop()
	})
	$('.open-filters').addEventListener('click', e => {
		e.currentTarget.setAttribute('aria-expanded', $('#filters').classList.toggle('open'))
	})
	list.addEventListener('click', e => {
		if (e.target.closest('.group-of')) {
			reset()
			chosen.group.add(e.target.textContent)
			update()
			scrollTo({ top: 0 })
		}
		// also when the address already is this one
		const link = e.target.closest('a[href^="#"]')
		if (link && link.hash === location.hash) go()
	})
	list.addEventListener('toggle', e => { if (e.target.open) all('pre.sk', e.target).forEach(painted) }, true)
	list.addEventListener('click', e => { const s = e.target.closest('summary'); if (s) delete s.parentElement.dataset.auto })
	document.addEventListener('keydown', e => {
		if (e.ctrlKey || e.metaKey || e.altKey) return
		if (e.key === '/' && !e.target.matches('input, textarea')) { e.preventDefault(); search.focus(); search.select() }
		if (e.key === 'Escape' && e.target === search && search.value) { e.preventDefault(); search.value = ''; update() }
	})

	// a link to an entry shows it, whatever was searched before
	function go() {
		const target = document.getElementById(decodeURIComponent(location.hash.slice(1)))
		if (!target?.matches('.entry')) return
		if (target.hidden || search.value) reset()
		$('details', target).open = true
		// the entries above get their real height when they come into view, so it takes a second look
		target.scrollIntoView()
		requestAnimationFrame(() => target.scrollIntoView())
	}
	addEventListener('hashchange', go)
	update()
	go()
}
