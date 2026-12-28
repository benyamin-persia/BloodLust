// Runs in every page and does one thing: when a link is clicked while the key for it is held, it
// says so, and the browser keeps the download that comes of it.

(() => {
	const api = globalThis.browser ?? globalThis.chrome;
	let hold = "altKey";
	api.storage.local.get({ hold }).then((found) => {
		hold = found.hold;
	});
	api.storage.onChanged.addListener((changes) => {
		if (changes.hold) hold = changes.hold.newValue ?? "altKey";
	});
	const tell = (event) => {
		// After an update of the extension this copy is an orphan without an id.
		if (hold && event[hold] && event.isTrusted && api.runtime?.id) api.runtime.sendMessage({ held: true });
	};
	addEventListener("click", tell, true);
})();
