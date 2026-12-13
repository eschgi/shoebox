// Shoebox's UI: loads the system's facts and the settings, then shows the first start or the library. The window
// starts hidden and is shown once the first screen has drawn.

// The frame's styles before the screens' own.
import "./styles/app.css";
import { useCallback, useEffect, useEffectEvent, useState, type ReactNode } from "react";
import type { Backend } from "./api/backend";
import type { Settings, StartupState, SystemInfo } from "./api/types";
import { ConfirmDialog } from "./components/Dialog";
import { trackFirstPresses } from "./components/doubleClick";
import { Sidebar } from "./components/Sidebar";
import { ToastHost } from "./components/ToastHost";
import { resolveLanguage } from "./i18n/format";
import { DragProvider } from "./folders/drag";
import { TransferCard, TransfersProvider } from "./folders/transfers";
import { createI18n, I18nProvider, useI18n } from "./i18n/i18n";
import { AlbumPage } from "./pages/AlbumPage";
import { AlbumsPage } from "./pages/AlbumsPage";
import { DuplicatesPage } from "./pages/DuplicatesPage";
import { FirstStart } from "./pages/FirstStart";
import { FoldersPage } from "./pages/FoldersPage";
import { ReceivePage } from "./pages/ReceivePage";
import { SearchPage } from "./pages/SearchPage";
import { SettingsPage } from "./pages/SettingsPage";
import { TimelinePage } from "./pages/TimelinePage";
import {
  BackendProvider,
  errorText,
  IndexStatusProvider,
  LibraryProvider,
  NavigationProvider,
  SettingsProvider,
  SystemProvider,
  ToastProvider,
  useBackend,
  useNavigation,
  useSettings,
  useSystem,
  useToast,
  type Route,
} from "./state/app";
import type { SearchState } from "./search/query";
import { PaletteContext, SearchPalette } from "./search/SearchPalette";
import { FullscreenProvider } from "./state/fullscreen";
import { ReceiveProvider } from "./state/receive";
import { useApplyTheme } from "./theme/theme";

/**
 * Shows the window once the first screen is in the page. Not from requestAnimationFrame: a hidden window draws no
 * frames (WebView2 and WebKitGTK pause them), so the call would wait for the window that waits for it.
 */
function useShowWindow(backend: Backend) {
  useEffect(() => {
    void backend.showWindow().catch(() => undefined);
  }, [backend]);
}

/** The theme on the page and the language of the words, both following the settings. */
function Appearance({ children }: { children: ReactNode }) {
  const backend = useBackend();
  const system = useSystem();
  const { settings } = useSettings();
  useApplyTheme(backend, settings.theme, settings.nightTheme, settings.accent);
  const language = resolveLanguage(settings.language, system.uiLanguages);
  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);
  return (
    <I18nProvider choice={settings.language} uiLanguages={system.uiLanguages} regionLocale={system.regionLocale}>
      {children}
    </I18nProvider>
  );
}

function Page({ route, query, onQuery }: { route: Route; query: string; onQuery(query: string): void }) {
  switch (route.page) {
    case "timeline":
      return <TimelinePage select={route.select} />;
    case "albums":
      return <AlbumsPage tab={route.tab} query={query} onQuery={onQuery} />;
    case "album":
      return <AlbumPage album={route.album} />;
    case "folders":
      return <FoldersPage folder={route.folder ?? null} select={route.select} />;
    case "receive":
      return <ReceivePage />;
    case "duplicates":
      return <DuplicatesPage />;
    case "search":
      return <SearchPage key={JSON.stringify(route.search)} search={route.search} open={route.open ?? null} />;
    case "settings":
      return <SettingsPage />;
  }
}

function Library() {
  const { route } = useNavigation();
  const [query, setQuery] = useState("");
  // The search window: closed, or open with the search it starts from.
  const [palette, setPalette] = useState<{ initial: SearchState | undefined } | null>(null);
  const open = useCallback((initial?: SearchState) => setPalette({ initial }), []);
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && (event.key === "k" || event.key === "K")) {
        event.preventDefault();
        open();
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [open]);
  return (
    <PaletteContext.Provider value={open}>
      <div className="app">
        <Sidebar onSearch={() => open()} />
        <main className="main">
          <Page route={route} query={query} onQuery={setQuery} />
        </main>
        {palette && <SearchPalette initial={palette.initial} onClose={() => setPalette(null)} />}
      </div>
    </PaletteContext.Provider>
  );
}

/**
 * The first time the window is closed while Shoebox stays in the notification area, the app asks the UI to say so
 * (`close-requested`) before the window hides; afterwards it hides at once.
 */
function CloseHint() {
  const backend = useBackend();
  const { t } = useI18n();
  const { update } = useSettings();
  const [asked, setAsked] = useState(false);
  const [startup, setStartup] = useState<StartupState | null>(null);
  const [startWithWindows, setStartWithWindows] = useState(false);
  useEffect(
    () =>
      backend.onCloseRequested(() => {
        setAsked(true);
        // Offered here once, unticked, to a Shoebox that can start with Windows and does not yet.
        backend.startupState().then(setStartup, () => undefined);
      }),
    [backend],
  );
  if (!asked) {
    return null;
  }
  const answer = (quit: boolean) => {
    setAsked(false);
    update({ closeHintShown: true });
    // Set before Shoebox quits or hides, so that quitting cannot cut it short.
    const started = startWithWindows ? backend.setStartWithWindows(true) : Promise.resolve();
    void started
      .catch(() => undefined)
      .then(() => (quit ? backend.quit() : backend.hideWindow()))
      .catch(() => undefined);
  };
  return (
    <ConfirmDialog
      title={t.closeHintTitle}
      detail={t.closeHintDetail}
      confirmLabel={t.closeHintOk}
      cancelLabel={t.quitShoebox}
      onConfirm={() => answer(false)}
      onCancel={() => answer(true)}
      onDismiss={() => setAsked(false)}
    >
      {startup?.available && !startup.enabled && (
        <label className="dialog-option">
          <input
            type="checkbox"
            checked={startWithWindows}
            onChange={(event) => setStartWithWindows(event.target.checked)}
          />
          {t.closeHintStartWithWindows}
        </label>
      )}
    </ConfirmDialog>
  );
}

function Shell() {
  const backend = useBackend();
  const { t } = useI18n();
  const { settings, failure } = useSettings();
  const toast = useToast();
  useShowWindow(backend);
  // Only a new failure is worth a toast, in the words of the moment.
  const say = useEffectEvent((error: unknown) => toast.show({ message: errorText(t, error), tone: "error" }));
  useEffect(() => {
    if (failure) {
      say(failure);
    }
  }, [failure]);
  return (
    <>
      {settings.firstRunDone ? (
        <NavigationProvider>
          <TransfersProvider>
            <DragProvider>
              <Library />
            </DragProvider>
            <TransferCard />
          </TransfersProvider>
          <ToastHost />
          <CloseHint />
        </NavigationProvider>
      ) : (
        <>
          <FirstStart />
          <ToastHost />
        </>
      )}
    </>
  );
}

function BootFailed({ backend, error, onRetry }: { backend: Backend; error: unknown; onRetry(): void }) {
  useShowWindow(backend);
  const languages = typeof navigator === "undefined" ? [] : [...navigator.languages];
  const { t } = createI18n(resolveLanguage("system", languages), languages[0] ?? "en-GB");
  return (
    <div className="boot-failed">
      <div className="empty">
        <h2>{t.loadFailed}</h2>
        <p>{errorText(t, error)}</p>
        <button type="button" className="btn btn-primary" onClick={onRetry}>
          {t.tryAgain}
        </button>
      </div>
    </div>
  );
}

type Boot = { system: SystemInfo; settings: Settings; attempt: number } | { error: unknown; attempt: number };

/** No menu of the browser's: a right-click shows Shoebox's own menu where it has one, else nothing; a field and text
 * that can be selected keep the browser's, for Copy and Paste. */
function noBrowserMenu(event: MouseEvent) {
  const target = event.target;
  if (target instanceof Element && target.closest("input, textarea, [contenteditable], .selectable")) {
    return;
  }
  event.preventDefault();
}

export function App({ backend }: { backend: Backend }) {
  const [boot, setBoot] = useState<Boot | null>(null);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => trackFirstPresses(), []);
  useEffect(() => {
    document.addEventListener("contextmenu", noBrowserMenu);
    return () => document.removeEventListener("contextmenu", noBrowserMenu);
  }, []);
  useEffect(() => {
    let current = true;
    Promise.all([backend.systemInfo(), backend.settings()]).then(
      ([system, settings]) => {
        if (current) {
          setBoot({ system, settings, attempt });
        }
      },
      (error: unknown) => {
        if (current) {
          setBoot({ error, attempt });
        }
      },
    );
    return () => {
      current = false;
    };
  }, [backend, attempt]);

  if (!boot) {
    return null;
  }
  if ("error" in boot) {
    return (
      <BootFailed
        backend={backend}
        error={boot.error}
        onRetry={() => {
          setBoot(null);
          setAttempt((value) => value + 1);
        }}
      />
    );
  }
  return (
    <BackendProvider backend={backend}>
      <SystemProvider system={boot.system}>
        <SettingsProvider initial={boot.settings}>
          <Appearance>
            <ToastProvider>
              <LibraryProvider>
                <IndexStatusProvider>
                  <ReceiveProvider>
                    <FullscreenProvider>
                      <Shell />
                    </FullscreenProvider>
                  </ReceiveProvider>
                </IndexStatusProvider>
              </LibraryProvider>
            </ToastProvider>
          </Appearance>
        </SettingsProvider>
      </SystemProvider>
    </BackendProvider>
  );
}
