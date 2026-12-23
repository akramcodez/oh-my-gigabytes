import type { Metadata, Viewport } from "next";
import { Analytics } from "@vercel/analytics/next";
import { Geist, Geist_Mono, Newsreader } from "next/font/google";
import { DESCRIPTION, NAME, REPO, SITE, TAGLINE } from "@/lib/site";
import "./globals.css";

const mono = Geist_Mono({ subsets: ["latin"], variable: "--font-mono", display: "swap" });
const sans = Geist({ subsets: ["latin"], variable: "--font-sans", display: "swap" });
const serif = Newsreader({ subsets: ["latin"], style: ["normal", "italic"], variable: "--font-serif", display: "swap" });

export const metadata: Metadata = {
  metadataBase: new URL(SITE),
  title: {
    default: "OMG (Oh My Gigabytes): disk space analyzer and cleaner for developers",
    template: "%s | OMG",
  },
  description: DESCRIPTION,
  applicationName: "OMG",
  keywords: [
    "disk space analyzer",
    "disk usage",
    "free up disk space",
    "storage cleaner",
    "developer tools",
    "terminal",
    "TUI",
    "CLI",
    "node_modules",
    "Xcode DerivedData",
    "Docker cleanup",
    "cache cleanup",
    "macOS",
    "Linux",
    "Windows",
  ],
  authors: [{ name: "OMG contributors", url: REPO }],
  creator: "OMG contributors",
  category: "developer tools",
  alternates: { canonical: "/" },
  robots: { index: true, follow: true, googleBot: { index: true, follow: true, "max-image-preview": "large" } },
  openGraph: {
    type: "website",
    url: "/",
    siteName: "OMG",
    title: NAME,
    description: TAGLINE,
    locale: "en_US",
  },
  twitter: {
    card: "summary_large_image",
    title: NAME,
    description: TAGLINE,
  },
  icons: { icon: "/logo.svg", apple: "/apple-icon" },
  formatDetection: { telephone: false, email: false, address: false },
};

export const viewport: Viewport = {
  themeColor: "#f4f2ec",
  width: "device-width",
  initialScale: 1,
};

const themeScript = `(function(){
  const root = document.documentElement;
  const system = matchMedia("(prefers-color-scheme: dark)");
  function sync() {
    let theme;
    try { theme = localStorage.getItem("omg-site-theme"); } catch {}
    root.dataset.theme = theme === "dark" || (theme === "auto" && system.matches) ? "dark" : "light";
  }
  function icon() {
    document.querySelectorAll('link[rel="icon"]').forEach(link => link.href = "/logo-" + root.dataset.theme + ".svg");
  }
  sync();
  window.addEventListener("storage", e => { if (!e.key || e.key === "omg-site-theme") sync(); });
  window.addEventListener("pageshow", e => { if (e.persisted) sync(); });
  system.addEventListener("change", sync);
  new MutationObserver(icon).observe(root, {attributes: true, attributeFilter: ["data-theme"]});
  document.addEventListener("DOMContentLoaded", icon);
})();`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${mono.variable} ${sans.variable} ${serif.variable}`} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
      </head>
      <body>
        {children}
        <Analytics />
      </body>
    </html>
  );
}
