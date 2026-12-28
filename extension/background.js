import { start } from "./lib/watch.js";

start(globalThis.browser ?? globalThis.chrome);
