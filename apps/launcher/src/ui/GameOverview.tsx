// Blocks of the slim game overview (pages/GamePage.tsx): the mods loaded in the profile, the game's
// screenshots and clips, and its news.
import { useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Newspaper, Package, Play } from 'lucide-react';
import { go, useHubState } from '../state';
import { isNative, backend } from '../data/backend';
import { newsGameOf, type NewsItem } from '../data/hub';
import { useNews } from '../data/news';
import { timeAgo } from '../data/model';
import { Thumb, type Item } from '../pages/Media';
import { ModIcon, SectionHead, useCachedImage } from './common';
import { tp, useT } from '../i18n';
import type { GameView, Profile } from '../data/types';

/** The mods the active profile loads, as chips (icon + name); a click opens the Mods tab. */
export function InProfile({ g, profile, extra, onMods }: { g: GameView; profile: Profile | null; extra?: string[]; onMods: () => void }) {
  const hub = useHubState();
  const t = useT();
  const items = useMemo(() => {
    const own = g.modSystem === 'TMLoader' && profile ? profile.mods.map((pm) => hub.mods.find((m) => m.id === pm.id) ?? { id: pm.id, name: pm.id, icon: null }) : [];
    return [...own, ...(extra ?? []).map((name) => ({ id: name, name, icon: null }))];
  }, [g.modSystem, profile, hub.mods, extra]);
  if (!items.length) return null;
  return (
    <section className="gp-block">
      <SectionHead hd title={t('rw.inProfile')} sub={<button onClick={onMods}>{tp('common.mods', items.length)} {'→'}</button>} />
      <div className="gp-chips">
        {items.map((m) => (
          <button className="gp-chip" key={m.id} onClick={onMods} title={m.name}>
            <ModIcon mod={m} size={22} /><span className="ellip">{m.name}</span>
          </button>
        ))}
      </div>
    </section>
  );
}

interface Listing { items: Item[] }
/** Folder family of the Media page for a launcher game. */
const mediaFamily = (id: string) => (id === 'tmnf' || id === 'tmuf' ? 'forever' : id.startsWith('tm2-') || id === 'sm-storm' ? 'maniaplanet' : id);

/** A few screenshots and clips of this game (the Media page's files); nothing when there are none. */
export function GameMedia({ g }: { g: GameView }) {
  const t = useT();
  const [items, setItems] = useState<Item[]>([]);
  useEffect(() => {
    if (!isNative) return;
    let live = true;
    invoke<Listing>('media_list').then((l) => { if (live) setItems(l.items); }).catch(() => undefined);
    return () => { live = false; };
  }, [g.id]);
  const mine = items.filter((i) => i.game === mediaFamily(g.id)).slice(0, 4);
  if (!mine.length) return null;
  return (
    <section className="gp-block">
      <SectionHead hd title={t('rw.media')} sub={<button onClick={() => go('media')}>{t('rw.gallery')} {'→'}</button>} />
      <div className="gp-media">
        {mine.map((i) => (
          <button className="media-thumb" key={i.path} aria-label={i.name} onClick={() => go('media')}>
            <Thumb item={i} />
            {i.kind === 'video' && <span className="media-play"><Play size={16} fill="currentColor" /></span>}
          </button>
        ))}
      </div>
    </section>
  );
}

const isTm2 = (g: string) => g === 'tm2' || g.startsWith('tm2-');

function NewsRow({ n }: { n: NewsItem }) {
  const t = useT();
  const src = useCachedImage(n.image);
  return (
    <button className="gp-news-row" onClick={() => backend.openExternal(n.url)} title={n.url}>
      <span className="gp-news-img">{src ? <img src={src} alt="" loading="lazy" /> : n.kind === 'release' ? <Package size={18} strokeWidth={1.4} /> : <Newspaper size={18} strokeWidth={1.4} />}</span>
      <span className="min0">
        <span className="gp-news-meta">{n.kind === 'release' ? t('news.release') : t('news.exchange')} · {timeAgo(n.date)}</span>
        <b className="clamp2">{n.title}</b>
      </span>
    </button>
  );
}

/** The newest news of this game (a short list; the News page has the rest). */
export function GameNews({ g }: { g: GameView }) {
  const t = useT();
  const { items } = useNews(400);
  const mine = items.filter((n) => n.games.some((x) => { const id = newsGameOf(x); return id === g.id || (isTm2(g.id) && isTm2(id)); })).slice(0, 4);
  if (!mine.length) return null;
  return (
    <section className="gp-block">
      <SectionHead hd title={t('home.news')} sub={<button onClick={() => go('news')}>{t('rw.all')} {'→'}</button>} />
      <div className="gp-news">{mine.map((n) => <NewsRow key={n.id} n={n} />)}</div>
    </section>
  );
}

/** Two-letter badge of a mod name ("TrackManiaForeverOpenXR" -> "TO"). */
const initials = (name: string) => name.replace(/([a-z])([A-Z])/g, '$1 $2').replace(/[^A-Za-z0-9 ]/g, ' ').split(/\s+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toUpperCase();

export function ReleaseCard({ n }: { n: NewsItem }) {
  const src = useCachedImage(n.image);
  const cut = n.title.lastIndexOf(' ');
  const name = cut > 0 ? n.title.slice(0, cut) : n.title;
  const ver = cut > 0 ? n.title.slice(cut + 1) : '';
  return (
    <button className="nw-rel" onClick={() => backend.openExternal(n.url)} title={n.url}>
      <span className="nw-rel-img">{src ? <img src={src} alt="" loading="lazy" /> : <b>{initials(name)}</b>}</span>
      <span className="min0">
        <b className="ellip">{name}</b>
        <span className="dim small ellip">{timeAgo(n.date)}</span>
      </span>
      {ver && <span className="nw-ver">{ver}</span>}
    </button>
  );
}


/** New mod releases for this game (Mods tab, right column); nothing when there are none. */
export function GameReleases({ g }: { g: GameView }) {
  const t = useT();
  const { items } = useNews(400);
  const mine = items.filter((n) => n.kind === 'release' && n.games.some((x) => { const id = newsGameOf(x); return id === g.id || (isTm2(g.id) && isTm2(id)); })).slice(0, 3);
  if (!mine.length) return null;
  return (
    <section className="gp-block">
      <SectionHead hd title={t('rw.newFor', { game: g.short })} />
      <div className="nw-rels">{mine.map((n) => <ReleaseCard key={n.id} n={n} />)}</div>
    </section>
  );
}
