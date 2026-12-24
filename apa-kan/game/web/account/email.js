import { request, sign } from "./api.js";

function intent(identity, operation, challenge) {
	return sign(identity, { type: "account.email_intent", operation, challenge });
}

export async function start(identity, address, enroll) {
	const email = address.trim().toLowerCase();
	const body = {email, vk: identity.vk};
	if (enroll) body.intent = await intent(identity, "request", email);
	const {id, resend_at_unix} = await request("/v1/email/start", body);
	return {email, id, resendAt: resend_at_unix};
}

export async function verify(identity, id, code) {
	try {
		return (await request("/v1/email/verify", {id, code, vk: identity.vk})).accounts;
	} catch (error) {
		if (error.status === 403) throw Error("Invalid or expired code. Check the latest email or request a new code.");
		throw error;
	}
}

export async function commit(identity, operation, id = "") {
	return request("/v1/email/commit", {intent: await intent(identity, operation, id)});
}
