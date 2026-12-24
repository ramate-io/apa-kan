// The page owns one same-origin worker. A separate reply port per move means
// even a late reply from an abandoned game cannot complete the next job.
let worker;

export function signMove(secret, body, id) {
	return new Promise((resolve, reject) => {
		const current = worker ??= new Worker(new URL("./sign-worker.js", document.baseURI), {
			type: "module",
		});
		const {port1, port2} = new MessageChannel();
		function finish() {
			clearTimeout(timer);
			current.removeEventListener("error", failed);
			port1.close();
		}
		function failed() {
			finish();
			current.terminate();
			if (worker === current) worker = null;
			reject();
		}
		const timer = setTimeout(failed, 15000);
		current.addEventListener("error", failed);
		port1.onmessage = ({data}) => {
			finish();
			if (typeof data === "string") resolve(data);
			else reject();
		};
		// The argument borrows wasm memory only during this synchronous call.
		const seed = secret.slice();
		try {
			current.postMessage({seed, body, id, port: port2}, [seed.buffer, port2]);
		} catch {
			seed.fill(0);
			failed();
		}
	});
}
