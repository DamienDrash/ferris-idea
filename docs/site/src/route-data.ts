// The head of every page, after Starlight has built it: one canonical address, the languages the
// page really exists in, a title for people who search, and structured data (src/lib/seo.mjs).
import { defineRouteMiddleware } from '@astrojs/starlight/route-data';
import { getCollection } from 'astro:content';
import { jsonLd, ogLocale, pageTitle, structuredData } from './lib/seo.mjs';

// As the components do, not through src/lib/locales.mjs: that reads the folder, which a built page
// cannot.
const LOCALES = Object.fromEntries(
	Object.entries(import.meta.glob<{ lang: string }>('./locales/*.json', { eager: true, import: 'default' })).map(([file, data]) => [
		file.slice('./locales/'.length, -'.json'.length),
		data,
	]),
);

// The published pages as "<locale>/<path>" or "<path>", the home page as "".
const pages = new Set(
	(await getCollection('docs', ({ data }) => !import.meta.env.PROD || !data.draft)).map(({ id }) => id.replace(/(^|\/)index$/, '')),
);
const tag = (locale?: string) => (locale ? LOCALES[locale].lang : 'en');

export const onRequest = defineRouteMiddleware((context) => {
	const route = context.locals.starlightRoute;
	const { data } = route.entry;
	const base = import.meta.env.BASE_URL.replace(/\/?$/, '/');
	const locale = route.locale;
	const path = context.url.pathname.slice(base.length).replace(/\/$/, '').replace(new RegExp(`^${locale ?? '(?!)'}(/|$)`), '');
	const address = (l: string | undefined, p: string) => new URL(base + [l, p].filter(Boolean).map((s) => s + '/').join(''), context.site).href;

	const notFound = path === '404';
	// A page without a translation is the English text under the language's address: it stays
	// readable there, and names the English page as the original.
	const canonical = address(route.isFallback ? undefined : locale, path);
	const translations = Object.keys(LOCALES).filter((l) => pages.has([l, path].filter(Boolean).join('/')));
	const title = data.seoTitle ?? data.title;

	const drop = (attrs: Record<string, unknown> = {}) =>
		attrs.rel === 'canonical' || attrs.hreflang !== undefined || attrs.property === 'og:locale' || attrs.property === 'og:url' || attrs.property === 'og:title' || attrs.property === 'og:type';
	const head = route.head.filter(({ tag, attrs }) => tag !== 'title' && !drop(attrs));
	const meta = (attrs: Record<string, string>) => head.push({ tag: 'meta', attrs, content: '' });
	const alternate = (hreflang: string, href: string) => head.push({ tag: 'link', attrs: { rel: 'alternate', hreflang, href }, content: '' });

	head.unshift({ tag: 'title', attrs: {}, content: pageTitle(title) });
	meta({ property: 'og:title', content: title });
	meta({ property: 'og:type', content: path === '' ? 'website' : 'article' });
	meta({ property: 'og:locale', content: ogLocale(tag(route.isFallback ? undefined : locale)) });
	if (notFound || data.noindex) meta({ name: 'robots', content: 'noindex' });
	if (!notFound) {
		head.push({ tag: 'link', attrs: { rel: 'canonical', href: canonical }, content: '' });
		meta({ property: 'og:url', content: canonical });
	}
	if (!notFound && !route.isFallback) {
		if (translations.length) {
			for (const l of [undefined, ...translations]) {
				alternate(tag(l), address(l, path));
				if (l !== locale) meta({ property: 'og:locale:alternate', content: ogLocale(tag(l)) });
			}
			alternate('x-default', address(undefined, path));
		}
		const facts = { path, title: data.title, description: data.description, lang: tag(locale), url: (p: string) => address(locale, p) };
		head.push({ tag: 'script', attrs: { type: 'application/ld+json' }, content: jsonLd(structuredData(facts)) });
	}
	// The owner's proof for the search engines' consoles, set where the site is built.
	if (path === '' && !locale) {
		const { SITE_GOOGLE_VERIFICATION: google, SITE_BING_VERIFICATION: bing } = process.env;
		if (google) meta({ name: 'google-site-verification', content: google });
		if (bing) meta({ name: 'msvalidate.01', content: bing });
	}
	route.head = head;
});
