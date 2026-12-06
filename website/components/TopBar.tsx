import Link from "next/link";
import { ViewTransition } from "react";
import { LuBookOpen, LuCompass } from "react-icons/lu";
import { SiNpm } from "react-icons/si";
import NavSponsors from "@/components/NavSponsors";
import Stars from "@/components/Stars";
import { banner } from "@/lib/banner";
import { NPM, SHOW_SPONSORS } from "@/lib/site";

export default function TopBar({ stars, current }: { stars: number | null; current?: "home" | "docs" | "guides" }) {
  const [mark1, mark2] = banner(["OMG"]);
  const mark = <pre className="mark" aria-hidden="true">{`${mark1}\n${mark2}`}</pre>;
  return (
    <ViewTransition name="topbar">
      <header className="topbar">
        {current === "home" ? (
          <a href="#top" className="brand" aria-label="OMG home">
            {mark}
          </a>
        ) : (
          <Link href="/" className="brand" aria-label="OMG home">
            {mark}
          </Link>
        )}
        <nav aria-label="Site" className="topbar-actions">
          {SHOW_SPONSORS && current === "home" && <NavSponsors />}
          <Link href="/docs" className="text-link" aria-label="Docs" aria-current={current === "docs" ? "page" : undefined}>
            <LuBookOpen aria-hidden="true" />
            <span className="nav-label">Docs</span>
          </Link>
          <Link href="/guides" className="text-link" aria-label="Guides" aria-current={current === "guides" ? "page" : undefined}>
            <LuCompass aria-hidden="true" />
            <span className="nav-label">Guides</span>
          </Link>
          <a href={NPM} className="text-link" aria-label="npm package">
            <SiNpm aria-hidden="true" />
            <span className="nav-label">npm</span>
          </a>
          <Stars initial={stars} />
        </nav>
      </header>
    </ViewTransition>
  );
}
