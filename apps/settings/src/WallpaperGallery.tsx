import { useEffect, useRef, useState } from "react";
import { Card, Row, SubRow, Select, Toggle } from "./controls";
import { applyWallpaper, loadWallpaperSelection, loadWallpaperSlideshow, setWallpaperSlideshow, loadWallpaperPreview, type WallpaperSlideshow } from "./config";
import { WALLPAPERS } from "./wallpaper-catalog";

interface WallpaperTexts {
  wallpaperGalleryTitle: string;
  wallpaperApplyLabel: string;
  wallpaperApplying: string;
  wallpaperApplyError: string;
  wallpaperNames: readonly string[];
  wallpaperAutomatic: string;
  wallpaperAutomaticHint: string;
  wallpaperInterval: string;
  wallpaperIntervalOptions: readonly string[];
  wallpaperSlideshowPreparing: string;
  wallpaperSlideshowError: string;
  saveRetry: string;
}

export function WallpaperGallery({ texts, onApplied }: { texts: WallpaperTexts; onApplied: (preview: string) => void }) {
  const [selected, setSelected] = useState<number | null>(null);
  const [pending, setPending] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const [slideshow, setSlideshow] = useState<WallpaperSlideshow>();
  const [changing, setChanging] = useState(false);
  const [slideshowFailed, setSlideshowFailed] = useState(false);
  const busy = useRef(false);
  const revision = useRef(0);
  const mounted = useRef(true);
  const reload = useRef<() => void>(() => {});

  useEffect(() => {
    let alive = true;
    mounted.current = true;
    const refresh = () => {
      if (busy.current) return;
      const current = ++revision.current;
      loadWallpaperSelection().then((id) => {
        if (alive && revision.current === current) setSelected(id);
      }).catch(() => { /* A failed selection read must not prevent a choice. */ });
      loadWallpaperSlideshow().then((state) => {
        if (alive && revision.current === current) { setSlideshow(state); setSlideshowFailed(false); }
      }).catch(() => { if (alive && revision.current === current) { setSlideshow(undefined); setSlideshowFailed(true); } });
    };
    reload.current = refresh;
    refresh();
    // Read only on entry/focus, never poll or overwrite a change made in Windows.
    window.addEventListener("focus", refresh);
    return () => { alive = false; mounted.current = false; window.removeEventListener("focus", refresh); };
  }, []);

  const choose = async (id: number, preview: string) => {
    if (busy.current) return;
    busy.current = true;
    revision.current += 1;
    setPending(id);
    setFailed(false);
    try {
      await applyWallpaper(id);
      onApplied(preview);
      if (mounted.current) setSelected(id);
      try {
        const state = await loadWallpaperSlideshow();
        if (mounted.current) { setSlideshow(state); setSlideshowFailed(false); }
      } catch {
        if (mounted.current) { setSlideshow(undefined); setSlideshowFailed(true); }
      }
    } catch {
      if (mounted.current) setFailed(true);
    } finally {
      busy.current = false;
      if (mounted.current) setPending(null);
    }
  };

  const changeSlideshow = async (enabled: boolean, minutes: number) => {
    if (busy.current) return;
    busy.current = true;
    revision.current += 1;
    setChanging(true);
    setSlideshowFailed(false);
    try {
      const state = await setWallpaperSlideshow(enabled, minutes);
      if (mounted.current) setSlideshow(state);
      const selected = await loadWallpaperSelection();
      if (mounted.current) setSelected(selected);
      const preview = await loadWallpaperPreview();
      if (mounted.current && preview) onApplied(preview);
    } catch {
      // A system call can partially succeed. Re-read rather than guessing state.
      try {
        const state = await loadWallpaperSlideshow();
        if (mounted.current) setSlideshow(state);
      } catch { if (mounted.current) setSlideshow(undefined); }
      if (mounted.current) setSlideshowFailed(true);
    } finally {
      busy.current = false;
      if (mounted.current) setChanging(false);
    }
  };

  const intervals = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
  const minutes = slideshow?.intervalMinutes ?? 10;
  const supportedInterval = intervals.includes(minutes);
  const options = intervals.map((value, index) => ({ value: String(value), label: texts.wallpaperIntervalOptions[index] }));

  return <Card title={texts.wallpaperGalleryTitle}>
    <Row label={texts.wallpaperAutomatic} hint={texts.wallpaperAutomaticHint}>
      <Toggle label={texts.wallpaperAutomatic} checked={slideshow?.enabled} disabled={changing || pending !== null}
        onChange={(enabled) => void changeSlideshow(enabled, supportedInterval ? minutes : 10)} />
    </Row>
    <SubRow open={slideshow?.enabled ?? false} label={texts.wallpaperInterval}>
      <Select label={texts.wallpaperInterval} value={supportedInterval ? String(minutes) : ""} options={options}
        placeholder={supportedInterval ? undefined : "—"}
        disabled={changing || pending !== null} onChange={(value) => void changeSlideshow(true, Number(value))} />
    </SubRow>
    {changing || slideshowFailed ? <p className="wallpaper-status" role={slideshowFailed ? "alert" : "status"}>
      {slideshowFailed ? texts.wallpaperSlideshowError : texts.wallpaperSlideshowPreparing}
      {slideshowFailed ? <> <button type="button" className="push" onClick={() => reload.current()}>{texts.saveRetry}</button></> : null}
    </p> : null}
    <div className="wallpaper-grid">
      {WALLPAPERS.map(({ id, preview, width, height }) => {
        const name = texts.wallpaperNames[id - 1];
        return <button type="button" className="wallpaper-choice" key={id}
          data-wallpaper-id={id} title={name}
          aria-label={texts.wallpaperApplyLabel.replace("{name}", name)}
          aria-pressed={selected === id} aria-busy={pending === id || undefined}
          disabled={pending !== null || changing} onClick={() => choose(id, preview)}>
          <span className="wallpaper-image">
            <img src={preview} width={width} height={height} loading="lazy" decoding="async" alt="" />
            {pending === id ? <span className="wallpaper-pending" aria-hidden="true" /> : null}
            {selected === id ? <span className="wallpaper-check" aria-hidden="true">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2"><path d="m4 8 2.5 2.5L12 5" /></svg>
            </span> : null}
            <span className="wallpaper-name" aria-hidden="true">{name}</span>
          </span>
        </button>;
      })}
    </div>
    {pending !== null || failed ? <p className="wallpaper-status" role={failed ? "alert" : "status"}>
      {failed ? texts.wallpaperApplyError : texts.wallpaperApplying}
    </p> : null}
  </Card>;
}
