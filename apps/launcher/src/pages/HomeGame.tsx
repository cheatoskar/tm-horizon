// Home: the selected game's start panel (profile, active mods, warnings), then events, servers and
// community of ALL games. Play on the hero opens this panel first unless
// "Start directly from Home" is on (Settings).
import { forwardRef, Fragment, useEffect, useSyncExternalStore, type ReactNode } from 'react';
import { AlertTriangle, Play as PlayIcon, Users } from 'lucide-react';
import { go, isTasProfile, useHubState } from '../state';
import { ModIcon, SectionHead, TmText } from '../ui/common';
import { communitiesFile, serversFile, upcomingEvents } from '../data/hub';
import { ExchangeEventCard, postFitsGame, useExchangeEvents } from '../ui/ExchangeEvents';
import { backend } from '../data/backend';
import { useCachedImage } from '../ui/common';
import { HubEventRow } from './CommunityServices';
import { tp, useT } from '../i18n';
import type { GameView } from '../data/types';
import type { GameId } from '@tm-hub/shared';
import { TmloaderSetupCard } from '../ui/TmloaderSetup';
import { onTmfChange, refreshTmfServers, tmfState } from '../data/tmfServers';
import { GameChip } from '../ui/common';
import { JoinGuideButton, needsJoinGuide } from '../ui/JoinGuide';
import { ensureHorizonActive, HORIZON_LEGACY_GAMES, horizonActiveOf, horizonActiveVersion, onHorizonActive, pickHorizonDir } from '../data/horizonActive';
import { moduleIconUrl, useModuleIconSet } from '../ui/moduleIcons';

/** Launcher game id -> hub data game id (events, servers). */
export function hubGame(id: string): GameId | null {
  const map: Record<string, GameId> = { 'tmn-eswc': 'eswc', 'tm-original': 'tmo', 'tm-sunrise': 'tms', 'tm-turbo': 'turbo' };
  return (map[id] ?? (/^(tmnf|tmuf|tm2020|tm2-canyon|tm2-stadium|tm2-valley|tm2-lagoon|sm-storm)$/.test(id) ? id : null)) as GameId | null;
}

/** ESWC, Sunrise, Original: Horizon Client sits in the game folder (no TMLoader profile), so its entry comes from the
 * Horizon status of that folder, loaded once per game without blocking the panel. */
function useLegacyHorizon(g: GameView) {
  useSyncExternalStore(onHorizonActive, horizonActiveVersion);
  const legacy = HORIZON_LEGACY_GAMES.includes(g.id) && g.installed;
  useEffect(() => {
    const h = backend.horizon;
    if (!legacy || !h) return;
    ensureHorizonActive(g.id, async () => {
      const dir = pickHorizonDir(await h.targets(g.id), backend.info?.().settings.selectedInstall?.[g.id]);
      return dir ? h.status(g.id, dir) : null;
    });
  }, [g.id, legacy]);
  return legacy ? horizonActiveOf(g.id) : null;
}

/** The selected game's start panel: profile, what is switched on, warnings, Play. */
export const GameStartPanel = forwardRef<HTMLElement, { g: GameView; highlight?: boolean }>(function GameStartPanel({ g, highlight }, ref) {
  const hub = useHubState();
  const t = useT();
  const hz = useLegacyHorizon(g);
  const iconSet = useModuleIconSet();
  const prof = hub.profileFor(g.id);
  const mods = (prof?.mods ?? []).map((pm) => hub.mods.find((m) => m.id === pm.id) ?? { id: pm.id, name: pm.id, icon: null });
  const updates = (prof?.mods ?? []).map((pm) => hub.mods.find((m) => m.id === pm.id)).filter((m) => m?.updateAvailable);
  const warnings: string[] = [];
  if (!g.installed) warnings.push(t('homeGame.notInstalled'));
  if (isTasProfile(prof)) warnings.push(t('homeGame.tasProfile'));
  if (updates.length) warnings.push(t('homeGame.updates', { mods: updates.map((m) => m!.name).join(', ') }));
  return (
    <section className={'panel game-start' + (highlight ? ' highlight' : '')} ref={ref}>
      <SectionHead hd title={t('home.activeMods')} sub={g.modSystem !== 'None' && mods.length + (hz ? 1 : 0) > 0 ? tp('common.mods', mods.length + (hz ? 1 : 0)) : undefined} />
      {g.modSystem !== 'None' && (
        <div className="gs-mods">
          {hz && (
            <span className="gs-mod" key="horizon-client" title={`${t('hh.title')} ${hz.version}`}><img className="mod-icon" src="app-icon.png" alt="" width={22} height={22} style={{ width: 22, height: 22 }} /><span className="ellip">{t('hh.title')}</span></span>
          )}
          {hz?.plugins.map((p) => {
            const own = moduleIconUrl(p.id, iconSet);
            return <span className="gs-mod" key={'hz:' + p.id} title={p.name}>{own ? <img className="mod-icon" src={own} alt="" width={22} height={22} style={{ width: 22, height: 22 }} /> : <span className="mod-icon ph" style={{ width: 22, height: 22 }}>{p.name.slice(0, 2)}</span>}<span className="ellip">{p.name}</span></span>;
          })}
          {mods.length ? mods.map((m) => (
            <span className="gs-mod" key={m.id} title={m.name}><ModIcon mod={m} size={22} /><span className="ellip">{m.name}</span></span>
          )) : !hz && <span className="dim small">{t('homeGame.noMods')}</span>}
        </div>
      )}
      {warnings.map((w) => <p key={w} className="small warn gs-warn"><AlertTriangle size={13} /> {w}</p>)}
      {g.family === 'forever' && g.installed && <TmloaderSetupCard compact />}
    </section>
  );
});

/** Hub data game id -> launcher game id (the way back of hubGame above). */
const LAUNCHER_OF: Record<string, string> = { eswc: 'tmn-eswc', tmo: 'tm-original', tms: 'tm-sunrise', turbo: 'tm-turbo' };
const launcherId = (hg: string | null | undefined) => (hg ? LAUNCHER_OF[hg] ?? hg : null);

/** "All →" link in a Home section heading. */
function AllLink({ page }: { page: 'events' | 'servers' | 'community' }) {
  const t = useT();
  return <button onClick={() => go(page)}>{t('rw.all')} {'→'}</button>;
}

/** Events of all games (not only the selected one): hub events plus the Exchange event posts of the installed
 * games, soonest first. */
export function HomeEvents() {
  const hub = useHubState();
  const t = useT();
  const installed = hub.games.filter((x) => x.installed);
  const xall = useExchangeEvents();
  const hubEvents = upcomingEvents(hub.mode);
  const titles = new Set(hubEvents.map((e) => e.name.trim().toLowerCase()));
  const posts = hub.mode === 'tas' ? [] : xall.filter((p) => installed.some((g) => postFitsGame(p, g.id)) && !titles.has(p.title.trim().toLowerCase()));
  type Item = { key: string; id: string; node: ReactNode };
  const items: Item[] = [
    ...hubEvents.map((e) => ({ key: e.start, id: 'h' + e.id, node: <HubEventRow e={e} /> })),
    ...posts.map((p) => ({ key: p.eventDate ?? '9999-' + p.date, id: 'x' + p.id, node: <ExchangeEventCard p={p} compact chip /> })),
  ].sort((a, b) => a.key.localeCompare(b.key)).slice(0, 4);
  return (
    <section className="panel home-live">
      <SectionHead hd title={t('home.tabEvents')} sub={<AllLink page="events" />} />
      <div className="events">
        {items.map((i) => <Fragment key={i.id}>{i.node}</Fragment>)}
        {items.length === 0 && <p className="dim small">{t('home.noEventsAll')}</p>}
      </div>
    </section>
  );
}

/** Takes `n` items from a list sorted best first, round robin over its games: the best of each game, then the
 * second of each, and so on. Games with `first(game)` true come first, the rest in the order of their best item. */
export function spreadByGame<T>(sorted: T[], game: (x: T) => string, first: (game: string) => boolean, n: number): T[] {
  const groups = new Map<string, T[]>();
  for (const x of sorted) {
    const k = game(x);
    (groups.get(k) ?? groups.set(k, []).get(k)!).push(x);
  }
  const order = [...groups.keys()].sort((a, b) => Number(first(b)) - Number(first(a)));
  const out: T[] = [];
  for (let round = 0; out.length < n; round++) {
    let any = false;
    for (const k of order) {
      const x = groups.get(k)![round];
      if (x === undefined) continue;
      any = true;
      out.push(x);
      if (out.length === n) break;
    }
    if (!any) break;
  }
  return out;
}

/** Top servers across all games, spread over the games. Join starts the game the server belongs to. */
export function HomeServers() {
  const hub = useHubState();
  const t = useT();
  // The hub's live list when it delivers (Launcher Preview: production hub, read only), else the bundled list;
  // bundled servers of games the live list does not cover are added.
  const tmf = useSyncExternalStore(onTmfChange, tmfState);
  useEffect(() => { void refreshTmfServers(); }, []);
  const live = tmf.state === 'ok' ? tmf.servers.filter((s) => !s.private) : [];
  const liveGames = new Set(live.map((s) => s.game));
  const bundled = serversFile.servers.filter((s) => !s.sample && !s.private && !(s.game && liveGames.has(s.game)));
  const seen = new Set<string>();
  const installed = (g: string | null | undefined) => {
    const lid = launcherId(g ?? null);
    return hub.games.some((x) => x.installed && (x.id === lid || (lid === 'tmnf' && x.id === 'tmuf')));
  };
  // Spread over the games (Trackmania alone would fill the list otherwise), installed games first.
  const servers = spreadByGame(
    [...live, ...bundled]
      .filter((s) => (seen.has(s.id) ? false : (seen.add(s.id), true)))
      .sort((a, b) => b.players - a.players || a.name.localeCompare(b.name)),
    (s) => s.game ?? '',
    installed,
    5,
  );
  return (
    <section className="panel home-live">
      <SectionHead hd title={t('home.tabServers')} sub={<AllLink page="servers" />} />
      <div className="gs-servers">
        {servers.map((s) => {
          const lid = launcherId(s.game);
          // A Nations server can also be joined with United.
          const cands = [lid, lid === 'tmnf' ? 'tmuf' : null].map((id) => (id ? hub.games.find((x) => x.id === id) : undefined));
          const g = cands.find((x) => x?.installed) ?? cands[0];
          return (
            <div className="gs-server" key={s.id}>
              {s.game && <GameChip id={s.game} />}
              <TmText text={s.nameRaw} className="ellip grow" title={s.name} />
              {s.source === 'hub-poll' && s.online === null
                ? <span className="pill tiny muted">{t('servers.noLive')}</span>
                : <span className="dim small nowrap"><Users size={12} /> {s.players}/{s.maxPlayers}</span>}
              {s.join && g?.installed && hub.mode !== 'tas' && <button className="btn ghost sm" onClick={() => hub.play(g.id, s.join)}><PlayIcon size={13} /> {t('homeGame.join')}</button>}
              {!s.join && g && needsJoinGuide(g.id) && <JoinGuideButton game={g.id} name={s.name} address={s.address ?? null} />}
            </div>
          );
        })}
        {servers.length === 0 && <p className="dim small">{t('home.noServersAll')}</p>}
      </div>
    </section>
  );
}

/** Words that tie a Discord server to a game (the community sheet has no game column). */
const COMMUNITY_WORDS: [string, RegExp][] = [
  // TM2020 first: "Original Corner (TM2020)" is a TM2020 server, not TrackMania Original.
  ['tm2020', /\b(tm2020|trackmania 2020|tmwt|cotd|nadeo)\b/i],
  ['tmnf', /\b(tmnf|tmuf|tmf|tmnf-x|tmuf-x|tmx|nations forever|united forever|trackmania forever)\b/i],
  ['tmn-eswc', /\b(eswc|nations|tmn)\b/i],
  ['tm-original', /\b(original|tmo|tm1)\b/i],
  ['tm-sunrise', /\b(sunrise|tms)\b/i],
  ['tm2-stadium', /\b(tm2|tm²|maniaplanet|canyon|valley|lagoon|stadium|shootmania|mania exchange)\b/i],
];

function CommAvatar({ icon, name }: { icon: string | null; name: string }) {
  const src = useCachedImage(icon);
  return src ? <img className="gs-ava" src={src} alt="" /> : <span className="gs-ava ph">{name.slice(0, 1).toUpperCase()}</span>;
}

/** The biggest Discord servers of all games, with the game where the list names or implies one. */
export function HomeCommunity() {
  const t = useT();
  const hub = useHubState();
  // Only servers tied to a TM game (big general ones like a streamer's or Ubisoft support would win on members
  // alone), spread over the games, installed games first.
  const tagged = communitiesFile.communities
    .filter((c) => c.active !== false && c.alive !== false && c.invite)
    .filter((c, i, all) => all.findIndex((x) => (x.invite ?? x.url) === (c.invite ?? c.url)) === i)
    .sort((a, b) => (b.members ?? 0) - (a.members ?? 0) || a.name.localeCompare(b.name))
    .map((c) => ({ c, game: c.games?.[0] ?? COMMUNITY_WORDS.find(([, re]) => re.test([c.name, c.guildName ?? '', c.section].join(' ')))?.[0] ?? null }))
    .filter((x) => x.game);
  const list = spreadByGame(tagged, (x) => x.game ?? '', (g) => hub.games.some((x) => x.installed && x.id === g), 5);
  return (
    <section className="panel home-live">
      <SectionHead hd title={t('home.tabCommunity')} sub={<AllLink page="community" />} />
      <div className="gs-comm">
        {list.map(({ c, game }) => (
          <button className="gs-comm-row" key={c.id} onClick={() => backend.openExternal(c.url)} title={c.guildName ?? c.name}>
            <CommAvatar icon={c.icon ?? null} name={c.name} />
            <span className="ellip grow">{c.name}</span>
            {game && <GameChip id={game} />}
            {c.members != null && <span className="dim small nowrap"><Users size={12} /> {c.members}</span>}
          </button>
        ))}
        {list.length === 0 && <p className="dim small">{t('home.noCommunityAll')}</p>}
      </div>
    </section>
  );
}
