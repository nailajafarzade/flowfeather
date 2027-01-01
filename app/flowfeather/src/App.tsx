import { Navigate, Route, Routes } from "react-router-dom";
import { FocusGuard } from "./components/FocusGuard";
import { isMobile } from "./device";
import { SiteHeader } from "./components/SiteHeader";
import { RangePage } from "./pages/RangePage";
import { TodayPage } from "./pages/TodayPage";

export function App() {
  return (
    <>
      {isMobile ? (
        <h1 className="px-4 pt-[calc(env(safe-area-inset-top)+1rem)] text-2xl font-semibold text-ink">Flowfeather</h1>
      ) : (
        <SiteHeader />
      )}
      <main className="mx-auto w-full max-w-3xl px-4 py-8">
        <FocusGuard />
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
