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
  ERR_UNMAPPED = 3,
  ROUTE_CORE = 'core',
  ROUTE_WASM = 'wasm',
  ROUTE_TEMPORAL = 'temporal',
  ROUTE_INTL = 'intl',
  ROUTE_EXCLUDED = 'excluded',
  ROUTE_UNMAPPED = 'unmapped',
  CACHE_TTL_MS = 24 * 3600 * 1000,
  REPO_DIR = join(import.meta.dirname, '..'),
  CACHE_DIR = '/tmp/reweb_compat_cache',
  fail = (code, msg) => {
    console.error(msg)
    process.exit(code)
  },
  verNum = (raw) => {
    if (typeof raw === 'number') return raw
    if (typeof raw !== 'string') return 0
    const parsed = Number.parseFloat(raw.replace(/^[^\d.]*/, ''))
    return Number.isFinite(parsed) ? parsed : 0
  },
  cacheFresh = async (file_path) => {
    try {
      const info = await stat(file_path)
      return Date.now() - info.mtimeMs < CACHE_TTL_MS
    } catch {
      return false
    }
  },
  jsonFetch = async (name, url, refresh) => {
    await mkdir(CACHE_DIR, { recursive: true })
    const file_path = join(CACHE_DIR, name + '.json')
    if (!refresh && (await cacheFresh(file_path))) {
      return JSON.parse(await read(file_path))
    }
    const res = await fetch(url)
    if (!res.ok) {
      fail(ERR_FETCH, 'Fetch failed ' + url + ' status=' + res.status)
    }
    const text = await res.text()
    write(file_path, text)
    return JSON.parse(text)
  },
  bcdPrefixMatch = (name, prefix_li) => {
    for (let idx = 0; idx < prefix_li.length; ++idx) {
      const prefix = prefix_li[idx]
      if (name === prefix || name.startsWith(prefix + '.')) return true
    }
    return false
  },
  caniuseRuleMatch = (id, rule_li) => {
    for (let idx = 0; idx < rule_li.length; ++idx) {
      const rule = rule_li[idx]
      if (rule.endsWith('-')) {
        if (id.startsWith(rule)) return true
      } else if (id === rule) {
        return true
      }
    }
    return false
  },
  routeBcdFeature = (name, route_map, exclude_li) => {
    if (bcdPrefixMatch(name, exclude_li)) return ROUTE_EXCLUDED
    const target_li = Object.keys(route_map)
    for (let idx = 0; idx < target_li.length; ++idx) {
      const target = target_li[idx]
      if (bcdPrefixMatch(name, route_map[target])) return target
    }
    return ROUTE_UNMAPPED
  },
  routeCaniuseFeature = (id, route_map) => {
    const target_li = Object.keys(route_map)
    for (let idx = 0; idx < target_li.length; ++idx) {
      const target = target_li[idx]
      if (caniuseRuleMatch(id, route_map[target])) return target
    }
    return ROUTE_UNMAPPED
  },
  routeCountInit = () => ({
    [ROUTE_CORE]: 0,
    [ROUTE_WASM]: 0,
    [ROUTE_TEMPORAL]: 0,
    [ROUTE_INTL]: 0,
    [ROUTE_EXCLUDED]: 0,
    [ROUTE_UNMAPPED]: 0
  }),
  caniuseSupport = (stats, browser, ver) => {
    const map = stats?.[browser]
    if (!map) return 'n'
    const raw = map[ver] ?? ''
    return raw.split(' ')[0] || 'n'
  },
  caniuseCurrentVerMap = (data, browser_li) => {
    const era_key_li = Object.keys(data.eras ?? {}),
      e0_idx = era_key_li.indexOf('e0'),
      latest = {}
    for (let idx = 0; idx < browser_li.length; ++idx) {
      const browser = browser_li[idx],
        agent = data.agents?.[browser],
        ver_li = agent?.versions ?? [],
        usage = agent?.usage_global ?? {}
      let current = e0_idx >= 0 ? (ver_li[e0_idx] ?? '') : ''
      if (!current || current === 'TP') {
        for (let rev = ver_li.length - 1; rev >= 0; --rev) {
          const ver = ver_li[rev]
          if (!ver || ver === 'TP') continue
          if ((usage[ver] ?? 0) > 0) {
            current = ver
            break
          }
        }
      }
      latest[browser] = current
    }
    return latest
  },
  caniuseCardHit = (id, item, cat_set, inc_set) => {
    if (inc_set.has(id)) return true
    const cat_li = item.categories ?? []
    for (let idx = 0; idx < cat_li.length; ++idx) {
      if (cat_set.has(cat_li[idx])) return true
    }
    return false
  },
  caniuseCollect = (data, conf) => {
    const browser_li = conf.browser_li,
      cat_set = new Set(conf.caniuse_category_li ?? []),
      inc_li = conf.caniuse_include_id_li ?? [],
      inc_set = new Set(inc_li),
      data_map = data.data ?? {},
      latest = caniuseCurrentVerMap(data, browser_li),
      full_li = [],
      partial_li = [],
      unmapped_li = [],
      route_count = routeCountInit()

    for (let idx = 0; idx < inc_li.length; ++idx) {
      if (!data_map[inc_li[idx]]) {
        fail(
          ERR_CONF,
          'Missing caniuse_include_id_li entry in caniuse.json: ' + inc_li[idx]
        )
      }
    }

    const entry_li = Object.entries(data_map)
    for (let idx = 0; idx < entry_li.length; ++idx) {
      const [id, item] = entry_li[idx]
      if (!caniuseCardHit(id, item, cat_set, inc_set)) continue

      let all_y = true,
        all_ya = true
      const ver_rec = {}
      for (let b_idx = 0; b_idx < browser_li.length; ++b_idx) {
        const browser = browser_li[b_idx],
          state = caniuseSupport(item.stats, browser, latest[browser])
        ver_rec[browser] = latest[browser] + ':' + state
        if (state !== 'y') all_y = false
        if (state !== 'y' && state !== 'a') all_ya = false
      }
      if (!all_y && !all_ya) continue

      const route = routeCaniuseFeature(id, conf.caniuse_route ?? {})
      route_count[route] = (route_count[route] ?? 0) + 1
      if (route === ROUTE_UNMAPPED) unmapped_li.push(id)
      if (route === ROUTE_EXCLUDED) continue

      const row = {
        id,
        title: item.title ?? id,
        route,
        support: ver_rec
      }
      if (all_y) full_li.push(row)
      else partial_li.push(row)
    }
    return { latest, full_li, partial_li, route_count, unmapped_li }
  },
  bcdItemSupported = (item) => {
    if (!item || !item.version_added || item.version_added === 'preview') {
      return [false, '']
    }
    if (item.version_removed || item.flags?.length) return [false, '']
    if (item.partial_implementation) return [false, '']
    return [true, String(item.version_added)]
  },
  bcdSupportOk = (entry) => {
    if (!entry) return [false, '']
    if (!Array.isArray(entry)) return bcdItemSupported(entry)
    for (let idx = 0; idx < entry.length; ++idx) {
      const res = bcdItemSupported(entry[idx])
      if (res[0]) return res
    }
    return [false, '']
  },
  bcdWalk = (node, path, browser_li, floor_map, out_li) => {
    if (!node || typeof node !== 'object') return
    const compat = node.__compat
    if (compat) {
      const status = compat.status ?? {}
      if (!status.deprecated && status.standard_track !== false) {
        const support = compat.support ?? {},
          ver_map = {}
        let all_supported = true,
          is_modern = false
        for (let idx = 0; idx < browser_li.length; ++idx) {
          const browser = browser_li[idx],
            [pass, ver] = bcdSupportOk(support[browser])
          if (!pass) {
            all_supported = false
            break
          }
          ver_map[browser] = ver
          if (verNum(ver) >= verNum(floor_map[browser] ?? 9999)) {
            is_modern = true
          }
        }
        if (all_supported) {
          out_li.push({
            path,
            modern: is_modern,
            ver: ver_map
          })
        }
      }
    }
    const key_li = Object.keys(node)
    for (let idx = 0; idx < key_li.length; ++idx) {
      const key = key_li[idx]
      if (key === '__compat') continue
      bcdWalk(node[key], path + '.' + key, browser_li, floor_map, out_li)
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
    const count = routeCountInit(),
      modern_li = [],
      unmapped_li = []
    for (let idx = 0; idx < raw_li.length; ++idx) {
      const item = raw_li[idx],
        route = routeBcdFeature(
          item.path,
          conf.bcd_route ?? {},
          conf.exclude_prefix_li ?? []
        )
      count[route] = (count[route] ?? 0) + 1
      if (route === ROUTE_UNMAPPED) unmapped_li.push(item.path)
      if (item.modern && route !== ROUTE_EXCLUDED) {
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
    const exclude_set = new Set(conf.web_feature_exclude_li ?? []),
      entry_li = Object.entries(data.features ?? {}),
      baseline_li = []
    for (let idx = 0; idx < entry_li.length; ++idx) {
      const [id, feat] = entry_li[idx],
        baseline_status = feat.status?.baseline
      if (baseline_status !== 'high' && baseline_status !== 'low') continue
      if (exclude_set.has(id)) continue

      const compat_li = feat.compat_features ?? []
      let is_js_wasm = false
      for (let sub = 0; sub < compat_li.length; ++sub) {
        if (
          compat_li[sub].startsWith('javascript.') ||
          compat_li[sub].startsWith('webassembly.')
        ) {
          is_js_wasm = true
          break
        }
      }
      if (!is_js_wasm) continue

      let route = ROUTE_CORE
      for (let sub = 0; sub < compat_li.length; ++sub) {
        const sub_route = routeBcdFeature(
          compat_li[sub],
          conf.bcd_route ?? {},
          conf.exclude_prefix_li ?? []
        )
        if (
          sub_route === ROUTE_WASM ||
          sub_route === ROUTE_TEMPORAL ||
          sub_route === ROUTE_INTL
        ) {
          route = sub_route
          break
        }
      }
      baseline_li.push({
        id,
        name: feat.name ?? id,
        baseline: baseline_status,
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
        .option('allow-unmapped', {
          type: 'boolean',
          default: false,
          describe: 'Allow unmapped BCD or Can I Use entries without failing'
        })
        .parse(),
      conf = load(await read(join(REPO_DIR, 'compat.nt')))
    if (!conf?.source?.caniuse || !conf?.source?.mdn_bcd) {
      fail(ERR_CONF, 'Invalid compat.nt config')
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
        (item) => item.baseline_date >= '2023-01-01'
      ),
      unmapped_total = bcd.unmapped_li.length + caniuse.unmapped_li.length,
      out_doc = {
        generated_at: new Date().toISOString(),
        latest_browser: caniuse.latest,
        summary: {
          caniuse_full_count: caniuse.full_li.length,
          caniuse_partial_count: caniuse.partial_li.length,
          caniuse_route_count: caniuse.route_count,
          bcd_total_supported: bcd.total_supported,
          bcd_route_count: bcd.count,
          bcd_modern_count: bcd.modern_li.length,
          baseline_js_wasm_count: baseline_li.length
        },
        caniuse_full_li: caniuse.full_li,
        caniuse_partial_li: caniuse.partial_li,
        recent_baseline_li,
        modern_bcd_li: bcd.modern_li,
        unmapped_bcd_li: bcd.unmapped_li,
        unmapped_caniuse_li: caniuse.unmapped_li
      },
      out_path = join(REPO_DIR, conf.out)
    write(out_path, dump(out_doc) + '\n')
    console.log(
      'compatSync ok:',
      out_path,
      'caniuse=' +
        caniuse.full_li.length +
        '+' +
        caniuse.partial_li.length +
        '(unmapped=' +
        caniuse.unmapped_li.length +
        ')',
      'bcd_total=' + bcd.total_supported,
      'modern_3browser=' + bcd.modern_li.length,
      'baseline=' + baseline_li.length,
      'unmapped_bcd=' + bcd.unmapped_li.length
    )
    if (unmapped_total > 0 && !argv.allowUnmapped) {
      fail(
        ERR_UNMAPPED,
        'Unmapped compat entries detected: bcd=' +
          bcd.unmapped_li.length +
          ' caniuse=' +
          caniuse.unmapped_li.length
      )
    }
  }

await compatSync()
