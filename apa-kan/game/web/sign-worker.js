import init, {sign_move} from "./apa-kan-sign.js";

const ready = init();
self.onmessage = async ({data: {seed, body, id, port}}) => {
	try {
		await ready;
		port.postMessage(sign_move(seed, body, id));
	} catch {
		port.postMessage(null);
	} finally {
		seed.fill(0);
		port.close();
	}
};
