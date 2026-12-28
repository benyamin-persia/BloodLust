// Runs inside a page when the menu asks for its links, so it can use nothing from outside itself.

/** All links of the page, or those that the selection touches. */
export function linksOnPage(selected) {
	const selection = getSelection();
	const wanted = (link) => !selected || selection.containsNode(link, true);
	return [...document.links]
		.filter((link) => /^https?:$/.test(link.protocol) && wanted(link))
		.map((link) => ({ url: link.href, name: link.download }));
}
