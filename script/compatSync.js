#!/usr/bin/env -S bun

import { mkdir, stat } from 'node:fs/promises'
import { join } from 'node:path'
import read from '@1-/read'
import write from '@3-/write'
import dump from '@i18n.site/nt/dump.js'
import load from '@i18n.site/nt/load.js'
import yargs from 'yargs'
import { hideBin } from 'yargs/helpers'

const ERR_CONF = 1,
  ERR_FETCH = 2,
  CACHE_TTL_MS = 24 * 3600 * 1000,
  REPO_DIR = join(import.meta.dirname, '..'),
  CACHE_DIR = '/tmp/reweb_compat_cache',
  FAIL = (code, msg) => {
    console.error(msg)
    process.exit(code)
  },
  verNum = (raw) => {
    if (typeof raw === 'number') return raw
    if (typeof raw !== 'string') return 0
    const n = Number.parseFloat(raw.replace(/^[^\d.]*/, ''))
    return Number.isFinite(n) ? n : 0
  },
  cacheFresh = async (fp) => {
    const info = await stat(fp).catch(() => null)
    if (!info) return false
    return Date.now() - info.mtimeMs < CACHE_TTL_MS
  },
  jsonFetch = async (name, url, refresh) => {
    await mkdir(CACHE_DIR, { recursive: true })
    const fp = join(CACHE_DIR, name + '.json')
    if (!refresh && (await cacheFresh(fp))) {
      return JSON.parse(await read(fp))
    }
    const res = await fetch(url)
    if (!res.ok) {
      FAIL(ERR_FETCH, 'Fetch failed ' + url + ' status=' + res.status)
    }
    const text = await res.text()
    await write(fp, text)
    return JSON.parse(text)
  },
  prefixMatch = (name, prefix_li) => {
    for (let i = 0; i < prefix_li.length; ++i) {
      const p = prefix_li[i]
      if (name === p || name.startsWith(p)) return true
    }
    return false
  },
  routeFeature = (name, route_map, exclude_li) => {
    if (prefixMatch(name, exclude_li)) return 'excluded'
    const key_li = Object.keys(route_map)
    for (let i = 0; i < key_li.length; ++i) {
      const target = key_li[i]
      if (prefixMatch(name, route_map[target])) return target
    }
    return 'unmapped'
  },
  caniuseSupport = (stats, browser, ver) => {
    const map = stats?.[browser]
    if (!map) return 'n'
    const raw = map[ver] ?? ''
    return raw.split(' ')[0] || 'n'
  },
  caniuseCollect = (data, conf) => {
    const browser_li = conf.browser_li,
      cat_set = new Set(conf.caniuse_category_li),
      inc_set = new Set(conf.caniuse_include_id_li),
      ign_li = conf.caniuse_ignore_id_li,
      latest = {},
      full_li = [],
      partial_li = []
    for (let i = 0; i < browser_li.length; ++i) {
      const b = browser_li[i],
        agent = data.agents?.[b],
        ver_li = agent?.versions ?? [],
        usage = agent?.usage_global ?? {}
      let cur = ''
      for (let j = ver_li.length - 1; j >= 0; --j) {
        const v = ver_li[j]
        if (!v || v === 'TP') continue
        if ((usage[v] ?? 0) > 0) {
          cur = v
          break
        }
      }
      if (!cur) {
        for (let j = ver_li.length - 1; j >= 0; --j) {
          const v = ver_li[j]
          if (v && v !== 'TP') {
            cur = v
            break
          }
        }
      }
      latest[b] = cur
    }
    const entry_li = Object.entries(data.data ?? {})
    for (let i = 0; i < entry_li.length; ++i) {
      const [id, item] = entry_li[i],
        item_cat_li = item.categories ?? []
      let hit = inc_set.has(id)
      if (!hit) {
        for (let c = 0; c < item_cat_li.length; ++c) {
          if (cat_set.has(item_cat_li[c])) {
            hit = true
            break
          }
        }
      }
      if (!hit) continue
      let ignored = false
      for (let k = 0; k < ign_li.length; ++k) {
        if (id.includes(ign_li[k])) {
          ignored = true
          break
        }
      }
      if (ignored && !inc_set.has(id)) continue
      let all_y = true,
        all_ya = true
      const ver_rec = {}
      for (let b_idx = 0; b_idx < browser_li.length; ++b_idx) {
        const b = browser_li[b_idx],
          st = caniuseSupport(item.stats, b, latest[b])
        ver_rec[b] = latest[b] + ':' + st
        if (st !== 'y') all_y = false
        if (st !== 'y' && st !== 'a') all_ya = false
      }
      if (all_y || all_ya) {
        const target = routeFeature(
            id,
            conf.feature_route,
            conf.exclude_prefix_li
          ),
          row = {
            id,
            title: item.title ?? id,
            route: target,
            support: ver_rec
          }
        if (all_y) full_li.push(row)
        else partial_li.push(row)
      }
    }
    return { latest, full_li, partial_li }
  },
  bcdSupportOk = (entry) => {
    if (!entry) return [false, '']
    const item = Array.isArray(entry) ? entry[0] : entry
    if (!item || !item.version_added) return [false, '']
    if (item.version_removed || item.flags?.length) return [false, '']
    if (item.partial_implementation) return [false, '']
    return [true, String(item.version_added)]
  },
  bcdWalk = (node, path, browser_li, floor_map, out_li) => {
    if (!node || typeof node !== 'object') return
    const compat = node.__compat
    if (compat) {
      const status = compat.status ?? {}
      if (!status.deprecated && status.standard_track !== false) {
        const support = compat.support ?? {},
          ver_map = {}
        let ok = true,
          is_modern = false
        for (let i = 0; i < browser_li.length; ++i) {
          const b = browser_li[i],
            [pass, ver] = bcdSupportOk(support[b])
          if (!pass) {
            ok = false
            break
          }
          ver_map[b] = ver
          if (verNum(ver) >= verNum(floor_map[b] ?? 9999)) is_modern = true
        }
        if (ok) {
          out_li.push({
            path,
            modern: is_modern,
            ver: ver_map
          })
        }
      }
    }
    const key_li = Object.keys(node)
    for (let i = 0; i < key_li.length; ++i) {
      const k = key_li[i]
      if (k === '__compat') continue
      bcdWalk(node[k], path + '.' + k, browser_li, floor_map, out_li)
    }
  },
  bcdCollect = (data, conf) => {
    const raw_li = []
    bcdWalk(
      data.javascript,
      'javascript',
      conf.browser_li,
      conf.modern_floor ?? {},
      raw_li
    )
    bcdWalk(
      data.webassembly,
      'webassembly',
      conf.browser_li,
      conf.modern_floor ?? {},
      raw_li
    )
    const count = {
        core: 0,
        wasm: 0,
        temporal: 0,
        intl: 0,
        excluded: 0,
        unmapped: 0
      },
      modern_li = [],
      unmapped_li = []
    for (let i = 0; i < raw_li.length; ++i) {
      const item = raw_li[i],
        route = routeFeature(
          item.path,
          conf.feature_route,
          conf.exclude_prefix_li
        )
      count[route] = (count[route] ?? 0) + 1
      if (route === 'unmapped') unmapped_li.push(item.path)
      if (item.modern && route !== 'excluded') {
        modern_li.push({
          path: item.path,
          route,
          ver: item.ver
        })
      }
    }
    return {
      total_supported: raw_li.length,
      count,
      modern_li,
      unmapped_li
    }
  },
  webFeatCollect = (data, conf) => {
    const entry_li = Object.entries(data.features ?? {}),
      baseline_li = []
    for (let i = 0; i < entry_li.length; ++i) {
      const [id, feat] = entry_li[i],
        st = feat.status?.baseline
      if (st !== 'high' && st !== 'low') continue
      const c_li = feat.compat_features ?? []
      let is_js_wasm = false
      for (let j = 0; j < c_li.length; ++j) {
        if (
          c_li[j].startsWith('javascript.') ||
          c_li[j].startsWith('webassembly.')
        ) {
          is_js_wasm = true
          break
        }
      }
      if (!is_js_wasm) continue
      let route = 'core'
      for (let j = 0; j < c_li.length; ++j) {
        const r = routeFeature(
          c_li[j],
          conf.feature_route,
          conf.exclude_prefix_li
        )
        if (r === 'wasm' || r === 'temporal' || r === 'intl') {
          route = r
          break
        }
      }
      baseline_li.push({
        id,
        name: feat.name ?? id,
        baseline: st,
        baseline_date: feat.status?.baseline_low_date ?? '',
        route
      })
    }
    return baseline_li
  },
  compatSync = async () => {
    const argv = await yargs(hideBin(process.argv))
        .option('refresh', {
          type: 'boolean',
          default: false,
          describe: 'Bypass local HTTP cache and re-fetch browser compat APIs'
        })
        .parse(),
      conf = load(await read(join(REPO_DIR, 'compat.nt')))
    if (!conf?.source?.caniuse || !conf?.source?.mdn_bcd) {
      FAIL(ERR_CONF, 'Invalid compat.nt config')
    }
    const [caniuse_json, bcd_json, wf_json] = await Promise.all([
        jsonFetch('caniuse', conf.source.caniuse, argv.refresh),
        jsonFetch('mdn_bcd', conf.source.mdn_bcd, argv.refresh),
        jsonFetch('web_features', conf.source.web_features, argv.refresh)
      ]),
      caniuse = caniuseCollect(caniuse_json, conf),
      bcd = bcdCollect(bcd_json, conf),
      baseline_li = webFeatCollect(wf_json, conf),
      recent_baseline_li = baseline_li.filter(
        (x) => x.baseline_date >= '2023-01-01'
      ),
      out_doc = {
        generated_at: new Date().toISOString(),
        latest_browser: caniuse.latest,
        summary: {
          caniuse_full_count: caniuse.full_li.length,
          caniuse_partial_count: caniuse.partial_li.length,
          bcd_total_supported: bcd.total_supported,
          bcd_route_count: bcd.count,
          bcd_modern_count: bcd.modern_li.length,
          baseline_js_wasm_count: baseline_li.length
        },
        caniuse_full_li: caniuse.full_li,
        caniuse_partial_li: caniuse.partial_li,
        recent_baseline_li,
        modern_bcd_li: bcd.modern_li,
        unmapped_bcd_li: bcd.unmapped_li
      },
      out_path = join(REPO_DIR, conf.out)
    await write(out_path, dump(out_doc) + '\n')
    console.log(
      'compatSync ok:',
      out_path,
      'bcd_total=' + bcd.total_supported,
      'modern_3browser=' + bcd.modern_li.length,
      'baseline=' + baseline_li.length,
      'unmapped=' + bcd.unmapped_li.length
    )
  }

await compatSync()
