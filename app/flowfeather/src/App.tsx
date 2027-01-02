import { Navigate, Route, Routes } from "react-router-dom";
import { FocusGuard } from "./components/FocusGuard";
import { isMobile } from "./device";
import { ThemeSwitch } from "./components/ThemeSwitch";
import { StudyMode } from "./components/StudyMode";
import { SiteHeader } from "./components/SiteHeader";
import { RangePage } from "./pages/RangePage";
import { TodayPage } from "./pages/TodayPage";

export function App() {
  return (
    <>
      {isMobile ? (
        <header className="flex items-center justify-between gap-3 px-4 pt-[calc(env(safe-area-inset-top)+1rem)]">
          <h1 className="text-2xl font-semibold text-ink">Flowfeather</h1>
          <ThemeSwitch />
        </header>
      ) : (
        <SiteHeader />
      )}
      <main className="mx-auto w-full max-w-3xl px-4 pt-6 pb-[calc(env(safe-area-inset-bottom)+2rem)]">
        <FocusGuard />
        <StudyMode />
        {isMobile ? null : (
        <Routes>
          <Route path="/" element={<Navigate to="/today" replace />} />
          <Route path="/today" element={<TodayPage />} />
          <Route path="/range" element={<RangePage />} />
        </Routes>
        )}
      </main>
    </>
  );
}
