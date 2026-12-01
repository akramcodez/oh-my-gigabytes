export const REPO = "https://github.com/akramcodez/oh-my-gigabytes";
export const CREATOR = "@akramcodez";
export const CREATOR_URL = "https://github.com/akramcodez";
export const CREATOR_NAME = "Sk Akram";
export const CREATOR_SITE = "https://akramcodez.com";
export const NPM = "https://www.npmjs.com/package/oh-my-gigabytes";
export const VERSION = "0.2.1";
// Last real content change of the home page and docs, for the sitemap.
export const UPDATED = "2026-11-29";
export const INSTALL = "npm install -g oh-my-gigabytes";

export const doc = (path: string) => `${REPO}/blob/main/${path}`;

export const SITE = (process.env.NEXT_PUBLIC_SITE_URL ?? "https://www.oh-my-gigabytes.com").replace(/\/$/, "");
export const NAME = "OMG (Oh My Gigabytes)";
export const TAGLINE = "See where your disk space went and take it back, from the terminal.";
export const DESCRIPTION =
  "OMG is a free, open source, keyboard-first disk space analyzer for developers on macOS, Linux and Windows. It finds tool caches, build folders, old toolchains, Docker leftovers and large files, explains each one, and deletes only what you confirm.";

export const SPONSOR_EMAIL = "skakram00zz@gmail.com";
export const SPONSOR_PRICE = "$49.99";
export const X_URL = "https://x.com/akramcodez";
export const SPONSOR_CONTACT = X_URL;

export const PERSON = {
  "@type": "Person",
  "@id": `${SITE}/#author`,
  name: CREATOR_NAME,
  alternateName: "akramcodez",
  url: CREATOR_SITE,
  sameAs: [CREATOR_URL, X_URL],
};

export const WEBSITE = {
  "@type": "WebSite",
  "@id": `${SITE}/#website`,
  name: "Oh My Gigabytes",
  alternateName: ["OMG", NAME],
  url: `${SITE}/`,
  inLanguage: "en",
  publisher: { "@id": PERSON["@id"] },
};

const DODO_CHECKOUT = (process.env.NEXT_PUBLIC_DODO_CHECKOUT_URL ?? "https://checkout.dodopayments.com").replace(/\/$/, "");
const DODO_PRODUCT = process.env.NEXT_PUBLIC_DODO_SPONSOR_PRODUCT ?? "";
export const SPONSOR_PAYMENTS = DODO_PRODUCT !== "";

export type SponsorForm = { name: string; link: string; description: string; email: string };

export function sponsorCheckout(form: SponsorForm) {
  const q = new URLSearchParams({
    quantity: "1",
    email: form.email,
    metadata_source: "website",
    metadata_sponsor_name: form.name,
    metadata_sponsor_link: form.link,
    metadata_sponsor_description: form.description,
    metadata_sponsor_email: form.email,
    redirect_url: `${SITE}/sponsor/thanks`,
  });
  return `${DODO_CHECKOUT}/buy/${DODO_PRODUCT}?${q}`;
}

export type Sponsor = { name: string; tagline: string; url: string; logo?: string; logoDark?: string; house?: boolean };
export const SPONSORS: Sponsor[] = [
  { name: "Oh My Gigabytes", tagline: "", url: REPO, logo: "/logo-light.svg", logoDark: "/logo-dark.svg", house: true },
];

// Sponsors are hidden until the first slots are filled; the components and checkout stay.
export const SHOW_SPONSORS = false;
