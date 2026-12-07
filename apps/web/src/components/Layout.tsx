import { useEffect } from "react";
import { Link, Outlet } from "react-router-dom";
import { usePublicSettings } from "@/hooks/queries";
import { useContextualEditionTheme } from "@/hooks/useContextualEditionTheme";
import { syncThemeColor } from "@/hooks/useTheme";
import { FinaleBanner } from "./FinaleBanner";
import { Navbar } from "./Navbar";

export function Layout() {
  const settings = usePublicSettings();
  const editionThemeKey = useContextualEditionTheme();
  const showBanner =
    settings.data?.globalBannerEnabled && settings.data.globalBannerText.trim().length > 0;
  const finalThemeEnabled =
    !editionThemeKey &&
    settings.data?.finalThemeEnabled === true &&
    !!settings.data?.featuredPool;
  const featuredPool = settings.data?.featuredPool;

  useEffect(() => {
    document.documentElement.classList.toggle("final-theme", finalThemeEnabled);
    syncThemeColor();
  }, [finalThemeEnabled, editionThemeKey]);

  return (
    <div className="flex min-h-screen flex-col">
      <Navbar />
      {finalThemeEnabled && featuredPool && <FinaleBanner poolName={featuredPool.poolName} eventName={featuredPool.eventName} />}
      {showBanner && (
        <div className="border-b border-yellow/40 bg-yellow/25 px-5 py-3 text-sm text-ink">
          <div className="mx-auto max-w-[1100px] font-medium">{settings.data?.globalBannerText}</div>
        </div>
      )}
      <div className="flex-1">
        <Outlet />
      </div>
      <footer className="mx-auto w-full max-w-[1100px] px-5 pb-8 pt-4 text-sm text-ink-muted">
        <div className="flex flex-wrap items-center justify-center gap-x-4 gap-y-2 rounded-lg border border-mint-dark/10 bg-card/55 px-4 py-4 text-center shadow-sm backdrop-blur-sm">
          <Link to="/terms" className="font-semibold text-mint-dark hover:underline">
            Termos de Uso
          </Link>
          <span className="hidden text-mint-dark/40 sm:inline">|</span>
          <Link to="/privacy" className="font-semibold text-mint-dark hover:underline">
            Política de Privacidade
          </Link>
          <span className="hidden text-mint-dark/40 sm:inline">|</span>
          <Link to="/contact" className="font-semibold text-mint-dark hover:underline">
            Contato
          </Link>
        </div>
        <section aria-label="Créditos TMDB" className="mt-3 flex flex-col items-center gap-2 text-center">
          <a href="https://www.themoviedb.org" target="_blank" rel="noreferrer" aria-label="The Movie Database">
            <img src="https://www.themoviedb.org/assets/2/v4/logos/blue_short.svg" alt="TMDB" className="h-5 w-auto" />
          </a>
          <p className="text-xs">This product uses the TMDB API but is not endorsed or certified by TMDB.</p>
        </section>
      </footer>
    </div>
  );
}
