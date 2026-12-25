-- The API role can create tables in public, not schemas or new databases.
-- Keep recovery data outside the ledger and the account projection.
CREATE TABLE public.ododo_private_contacts (
    reference text PRIMARY KEY,
    account text NOT NULL,
    address text NOT NULL,
    due bigint,
    notice text UNIQUE
);
CREATE INDEX ododo_private_contacts_address ON public.ododo_private_contacts (address);
CREATE INDEX ododo_private_contacts_due ON public.ododo_private_contacts (due) WHERE due IS NOT NULL;

CREATE TABLE public.ododo_private_requests (
    id text PRIMARY KEY,
    created bigint NOT NULL,
    peer text NOT NULL,
    address text NOT NULL,
    vk bytea NOT NULL,
    owner text,
    head text,
    mac bytea NOT NULL,
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
    delivered integer NOT NULL DEFAULT 0,
    verified integer NOT NULL DEFAULT 0,
    spent integer NOT NULL DEFAULT 0
);
CREATE INDEX ododo_private_requests_created ON public.ododo_private_requests (created);
CREATE INDEX ododo_private_requests_address ON public.ododo_private_requests (address);
CREATE INDEX ododo_private_requests_peer ON public.ododo_private_requests (peer);

CREATE TABLE public.ododo_private_candidates (
    request text REFERENCES public.ododo_private_requests(id) ON DELETE CASCADE,
    reference text REFERENCES public.ododo_private_contacts(reference) ON DELETE CASCADE,
    PRIMARY KEY (request, reference)
);

REVOKE ALL ON public.ododo_private_contacts, public.ododo_private_requests,
    public.ododo_private_candidates FROM PUBLIC;
