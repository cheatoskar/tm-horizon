import { useEffect, useMemo, useState } from 'react';
import { ExternalLink, History, Loader2, Newspaper, Package, Search } from 'lucide-react';
import { backend, type ExchangePost } from '../data/backend';
import { newsGameOf, projectsFile, titleOf, upcomingEvents, type NewsItem } from '../data/hub';
import { loadOlderNews, moreNews, useNews } from '../data/news';
import { timeAgo } from '../data/model';
import { go, useHubState } from '../state';
import { GameArt, SectionHead, useCachedImage } from '../ui/common';
import { HubEventRow } from './CommunityServices';
import { fmtDate, tp, useI18n, useT } from '../i18n';
import { ReleaseCard } from '../ui/GameOverview';

// Filter chips per game (hub.games ids, names from the games list). Items for no game in particular
// only show under "All". TM².MX (tm.mania.exchange) is one site for all four TrackMania² environments,
// so Canyon, Stadium, Valley and Lagoon share one chip ("tm2"). Turbo is its own game and only gets a
// chip when there is news for it (no feed covers it today).
const FILTER_GAMES = ['tmnf', 'tmuf', 'tmn-eswc', 'tm-original', 'tm-sunrise', 'tm2', 'tm-turbo', 'tm2020'];
const isTm2 = (g: string) => g === 'tm2' || g.startsWith('tm2-');
const hasGame = (n: NewsItem, id: string) => n.games.some((g) => { const x = newsGameOf(g); return id === 'tm2' ? isTm2(x) : x === id; });
/** The colour dot of a game chip and of the dot in front of a post's meta line. */
const GAME_DOT: Record<string, string> = { tmnf: '#d92828', tmuf: '#3987e5', 'tmn-eswc': '#c98500', 'tm-sunrise': '#d95926', 'tm-original': '#9085e9', tm2: '#7ad5ff', 'tm-turbo': '#e0b020', tm2020: '#2fbf71' };
const dotOf = (n: NewsItem) => { const id = n.games.map((g) => newsGameOf(g)).map((x) => (isTm2(x) ? 'tm2' : x)).find((x) => GAME_DOT[x]); return id ? GAME_DOT[id] : null; };

/** Date filter: posts of the last n days (0 = all). */
const RANGES = [7, 30, 365, 0] as const;
const RANGE_KEY: Record<number, string> = { 7: 'news.range7', 30: 'news.range30', 365: 'news.range365', 0: 'news.rangeAll' };

const SITE_LABEL: Record<string, string> = { 'tmnf.exchange': 'TMNF-X', 'tmuf.exchange': 'TMUF-X', 'tm.mania.exchange': 'TM²-X', 'trackmania.exchange': 'TMX' };

function useItemGame(n: NewsItem) {
  const hub = useHubState();
  for (const id of n.games) {
    const g = hub.games.find((x) => x.id === id || x.id === titleOf(id));
    if (g) return g;
  }
  return undefined;
}

function Cover({ n }: { n: NewsItem }) {
  const src = useCachedImage(n.image);
  const g = useItemGame(n);
  if (n.image && src) return <div className="nw-cover"><img src={src} alt="" loading="lazy" decoding="async" /></div>;
  if (g && n.kind === 'exchange') return <GameArt game={g} variant="thumb" className="nw-cover" />;
  return <div className="nw-cover ph">{n.kind === 'release' ? <Package size={28} strokeWidth={1.3} /> : <Newspaper size={28} strokeWidth={1.3} />}</div>;
}

function Tag({ n, pinned }: { n: NewsItem; pinned?: boolean }) {
  const t = useT();
  const dot = dotOf(n);
  return (
    <span className="nw-tag">
      {dot && <i className="nw-dot" style={{ background: dot }} />}
      {pinned ? <>{t('rw.pinned')} · TM Horizon</> : n.kind === 'release' ? t('news.release') : (n.site && SITE_LABEL[n.site.host]) || t('news.exchange')} · {timeAgo(n.date)}
    </span>
  );
}

function Foot({ n }: { n: NewsItem }) {
  const t = useT();
  return (
    <div className="nw-foot dim small">
      {n.author && <span className="ellip">{t('news.by', { name: n.author })}</span>}
      <div className="grow" />
      {n.site && (
        <button className="link-more" onClick={(e) => { e.stopPropagation(); go('maps', `${n.site!.game}@${n.site!.host}`); }} title={t('news.openSiteTip', { site: SITE_LABEL[n.site.host] ?? n.site.host })}>
          {t('news.openSite')}
        </button>
      )}
      <ExternalLink size={13} />
    </div>
  );
}

/** The pinned card: picture left, text right (a TM Horizon announcement, else the newest post with a picture). */
function Feature({ n, pinned, onOpen }: { n: NewsItem; pinned?: boolean; onOpen: () => void }) {
  return (
    <div className="nw-feature" role="link" tabIndex={0} onClick={onOpen} onKeyDown={(e) => { if (e.key === 'Enter') onOpen(); }} title={n.url}>
      <Cover n={n} />
      <div className="nw-feature-body">
        <Tag n={n} pinned={pinned} />
        <span className="nw-feature-title clamp3" title={n.title}>{n.title}</span>
        {n.text && <span className="nw-feature-text clamp3">{n.text}</span>}
        <Foot n={n} />
      </div>
    </div>
  );
}

export function News() {
  const t = useT();
  const { locale } = useI18n();
  const { items, loading, hasExchange } = useNews(2000);
  const [filter, setFilter] = useState('all');
  const [tab, setTab] = useState<'game' | 'mods'>('game');
  const [q, setQ] = useState('');
  const [sort, setSort] = useState<'new' | 'old'>('new');
  const [range, setRange] = useState<number>(0);
  const [olderBusy, setOlderBusy] = useState(false);
  // TM Horizon's own announcements (GitHub releases marked as news): the pinned card of the game news.
  const [horizon, setHorizon] = useState<ExchangePost[]>([]);
  useEffect(() => { backend.horizonNews?.().then((p) => setHorizon(p.slice(0, 3)), () => setHorizon([])); }, []);
  const tabItems = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const since = range ? Date.now() - range * 86_400_000 : 0;
    const l = items.filter((n) => (tab === 'mods') === (n.kind === 'release')
      && (!since || Date.parse(n.date) >= since)
      && (!needle || [n.title, n.text, n.author ?? ''].join(' ').toLowerCase().includes(needle)));
    return sort === 'old' ? [...l].reverse() : l;
  }, [items, tab, q, range, sort]);
  // Oldest Exchange post loaded: "Shows posts back to <date>".
  const oldestEx = useMemo(() => items.filter((n) => n.kind === 'exchange').reduce<string | null>((m, n) => (!m || n.date < m ? n.date : m), null), [items]);
  const older = async () => { setOlderBusy(true); await loadOlderNews(); setOlderBusy(false); };
  const now = Date.now();
  const all = upcomingEvents();
  const live = all.filter((e) => Date.parse(e.start) <= now);
  const soon = all.filter((e) => Date.parse(e.start) > now).slice(0, 4);

  const hub = useHubState();
  const allFilters = useMemo(() => FILTER_GAMES.flatMap((id) => {
    if (id === 'tm2') return [{ id, label: t('news.tm2'), tip: t('news.tm2Tip') }];
    const g = hub.games.find((x) => x.id === id);
    return g ? [{ id, label: g.short, tip: g.name }] : [];
  }), [hub.games, t]);
  const counts = useMemo(() => Object.fromEntries(allFilters.map((f) => [f.id, tabItems.filter((n) => hasGame(n, f.id)).length])), [tabItems, allFilters]);
  // Only games that have posts in this tab (the chosen one always stays, so it can be switched off).
  const filters = allFilters.filter((f) => counts[f.id] > 0 || filter === f.id);
  const shown = useMemo(() => (filter === 'all' ? tabItems : tabItems.filter((n) => hasGame(n, filter))), [tabItems, filter]);

  // Pinned card: TM Horizon's newest announcement (game news, no filter), else the newest item with its own picture.
  const pin = tab === 'game' && filter === 'all' && !q.trim() ? horizon[0] : undefined;
  const pinItem: NewsItem | undefined = pin ? { id: pin.id, kind: 'exchange', title: pin.title, text: pin.teaser, date: pin.date, url: pin.link, games: [pin.game], image: pin.image, author: pin.author } : undefined;
  const lead = pinItem ?? shown.find((n) => n.image) ?? shown[0];
  const rest = shown.filter((n) => n !== lead);
  const open = (n: NewsItem) => backend.openExternal(n.url);
  const releases = tab === 'game' ? items.filter((n) => n.kind === 'release' && projectsFile.projects.some((p) => p.id === n.projectId)).slice(0, 4) : [];
  const dayFmt = (iso: string) => {
    const d = new Date(iso);
    return { wd: new Intl.DateTimeFormat(locale, { weekday: 'short' }).format(d), day: d.getDate(), time: new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' }).format(d) };
  };
  const gameOfEvent = (g: string | undefined) => { const id = titleOf(g ?? null); return id ? hub.games.find((x) => x.id === id)?.short ?? null : null; };
  const hasSide = live.length > 0 || soon.length > 0 || releases.length > 0;

  return (
    <div className="page wide nw">
      <div className="nw-head">
        <div>
          <h1>{t('nav.news')}</h1>
          <span className="dim">{hasExchange ? t('news.sub') : t('news.subPreview')}</span>
        </div>
        <div className="seg nw-tabseg" role="tablist">
          {(['game', 'mods'] as const).map((k) => (
            <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? 'on' : ''} onClick={() => { setTab(k); setFilter('all'); }}>
              {t(k === 'game' ? 'news.tabGame' : 'news.tabMods')} <span className="nw-n">{items.filter((n) => (k === 'mods') === (n.kind === 'release')).length}</span>
            </button>
          ))}
        </div>
      </div>

      <div className="nw-filterbar">
        <div className="chips nw-filters">
          <button className={'fchip' + (filter === 'all' ? ' on' : '')} onClick={() => setFilter('all')}>{t('common.all')} <span className="dim">{tabItems.length}</span></button>
          {filters.map((f) => (
            <button key={f.id} className={'fchip' + (filter === f.id ? ' on' : '') + (counts[f.id] === 0 ? ' zero' : '')} title={f.tip} onClick={() => setFilter(f.id)}>
              <i className="nw-dot" style={{ background: GAME_DOT[f.id] ?? 'var(--dim)' }} />{f.label} <span className="dim">{counts[f.id]}</span>
            </button>
          ))}
        </div>
        <div className="nw-tools">
          <label className="search">
            <Search size={15} />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t('news.search')} aria-label={t('news.search')} />
          </label>
          <label className="select" title={t('news.range')}>
            <select value={range} onChange={(e) => setRange(Number(e.target.value))} aria-label={t('news.range')}>
              {RANGES.map((r) => <option key={r} value={r}>{t(RANGE_KEY[r])}</option>)}
            </select>
          </label>
          <label className="select">
            <select value={sort} onChange={(e) => setSort(e.target.value as 'new' | 'old')} aria-label={t('mods.sort')}>
              <option value="new">{t('news.sortNew')}</option>
              <option value="old">{t('news.sortOld')}</option>
            </select>
          </label>
        </div>
      </div>

      <div className={'nw-cols' + (hasSide ? '' : ' solo')}>
        <main className="nw-main">
          {lead && <Feature n={lead} pinned={!!pinItem} onOpen={() => open(lead)} />}

          {rest.length > 0 && (
            <>
              <SectionHead hd title={t('rw.latest')} sub={tp(tab === 'game' ? 'rw.posts' : 'rw.releases', rest.length)} />
              <div className="nw-grid3">
                {rest.map((n) => (
                  <div className="nw-card" key={n.id} role="link" tabIndex={0} onClick={() => open(n)} onKeyDown={(e) => { if (e.key === 'Enter') open(n); }} title={n.url}>
                    <Cover n={n} />
                    <div className="nw-card-body">
                      <Tag n={n} />
                      <b className="clamp2" title={n.title}>{n.title}</b>
                    </div>
                  </div>
                ))}
              </div>
            </>
          )}

          {!lead && !loading && (
            <div className="empty-state">
              <Newspaper size={42} strokeWidth={1.4} />
              <b>{q.trim() || range ? t('news.noMatch') : filter === 'all' ? t('news.none') : t('news.noneGame')}</b>
            </div>
          )}
          {hasExchange && tab === 'game' && oldestEx && (
            <div className="nw-older">
              <span className="dim small">{t('news.until', { date: fmtDate(oldestEx) })}</span>
              {moreNews()
                ? <button className="btn ghost sm" disabled={olderBusy} title={t('news.olderTip')} onClick={() => void older()}>{olderBusy ? <Loader2 size={14} className="spin" /> : <History size={14} />} {t('news.older')}</button>
                : <span className="dim small">{t('news.allLoaded')}</span>}
            </div>
          )}
          {loading && <div className="dim small nw-loading">{t('news.loading')}</div>}
        </main>

        {hasSide && (
          <aside className="nw-side">
            {live.length > 0 && (
              <section>
                <SectionHead hd title={t('news.live')} sub={<><i className="nw-dot live" />{live.length}</>} />
                <div className="nw-live-list">{live.map((e) => <HubEventRow key={e.id} e={e} />)}</div>
              </section>
            )}
            {soon.length > 0 && (
              <section>
                <SectionHead hd title={t('rw.comingUp')} />
                <div className="nw-soon">
                  {soon.map((e) => {
                    const d = dayFmt(e.start);
                    const gn = gameOfEvent(e.games[0]);
                    return (
                      <div className="nw-soon-row" key={e.id} title={e.description ?? e.name}>
                        <span className="nw-soon-day">{d.wd}<b>{d.day}</b></span>
                        <span className="min0"><b className="ellip">{e.name}</b><span className="dim small ellip">{[gn, d.time].filter(Boolean).join(' · ')}</span></span>
                      </div>
                    );
                  })}
                </div>
              </section>
            )}
            {releases.length > 0 && (
              <section>
                <SectionHead hd title={t('news.tabMods')} sub={<button onClick={() => { setTab('mods'); setFilter('all'); }}>{t('rw.all')} {'→'}</button>} />
                <div className="nw-rels">{releases.map((n) => <ReleaseCard key={n.id} n={n} />)}</div>
              </section>
            )}
          </aside>
        )}
      </div>
    </div>
  );
}
