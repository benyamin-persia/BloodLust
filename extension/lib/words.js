// Numbers as people read them.

const UNITS = ["B", "KB", "MB", "GB", "TB"];

/** 1500000 is `1.5 MB`. */
export function size(bytes) {
	const step = Math.min(Math.floor(Math.log10(Math.max(bytes, 1)) / 3), UNITS.length - 1);
	const count = bytes / 1000 ** step;
	return `${count.toFixed(step === 0 || count >= 100 ? 0 : 1)} ${UNITS[step]}`;
}

/** How far a download is: `1.5 MB of 3.0 MB`. */
export function progress({ done, size: whole }) {
	return whole === null ? size(done) : `${size(done)} of ${size(whole)}`;
}

const STATES = {
	resting: "Not started",
	waiting: "Waiting for its turn",
	preparing: "Contacting the server",
	running: "Downloading",
	finishing: "Putting it together",
	paused: "Paused",
	retrying: "Trying again soon",
};

/** The most that a popup can show in a useful way. */
const MOST = 30;

/** Those that are not over, and first what moves. */
export function inOrder(downloads) {
	const moves = ({ status }) => (status === "running" ? 0 : 1);
	return downloads.filter(state).toSorted((one, other) => moves(one) - moves(other)).slice(0, MOST);
}

/** The word for where a download stands, or nothing for one that is over. */
export function state({ status }) {
	return STATES[status];
}
