--
-- PostgreSQL database dump
--

SELECT pg_catalog.set_config('search_path', '', false);

--
-- Name: pg_trgm; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS pg_trgm WITH SCHEMA public;

--
-- Name: EXTENSION pg_trgm; Type: COMMENT; Schema: -; Owner: -
--

COMMENT ON EXTENSION pg_trgm IS 'text similarity measurement and index searching based on trigrams';

--
-- Name: vector; Type: EXTENSION; Schema: -; Owner: -
--

CREATE EXTENSION IF NOT EXISTS vector WITH SCHEMA public;

--
-- Name: EXTENSION vector; Type: COMMENT; Schema: -; Owner: -
--

COMMENT ON EXTENSION vector IS 'vector data type and ivfflat and hnsw access methods';

--
-- Name: _sqlx_migrations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public._sqlx_migrations (
    version bigint NOT NULL,
    description text NOT NULL,
    installed_on timestamp with time zone DEFAULT now() NOT NULL,
    success boolean NOT NULL,
    checksum bytea NOT NULL,
    execution_time bigint NOT NULL
);

--
-- Name: access_grants; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.access_grants (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    resource_type text NOT NULL,
    resource_id text NOT NULL,
    principal_type text NOT NULL,
    principal_id text NOT NULL,
    permission text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT access_grants_permission_check CHECK ((permission = ANY (ARRAY['read'::text, 'write'::text]))),
    CONSTRAINT access_grants_principal_type_check CHECK ((principal_type = ANY (ARRAY['user'::text, 'group'::text, 'anyone'::text]))),
    CONSTRAINT access_grants_resource_type_check CHECK ((resource_type = ANY (ARRAY['knowledge'::text, 'model'::text, 'prompt'::text, 'tool'::text, 'note'::text, 'channel'::text, 'file'::text, 'folder'::text])))
);

--
-- Name: api_keys; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.api_keys (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    key_hash text NOT NULL,
    hint text,
    name text,
    expires_at timestamp with time zone,
    last_used_at timestamp with time zone,
    revoked_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: aux_model_prefs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.aux_model_prefs (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    task text NOT NULL,
    model_route jsonb DEFAULT '{}'::jsonb NOT NULL,
    effort text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: chat_files; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.chat_files (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    chat_id uuid NOT NULL,
    message_id uuid,
    file_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: chats; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.chats (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    title text,
    chat jsonb,
    current_message_id uuid,
    folder_id uuid,
    share_id uuid,
    archived_at timestamp with time zone,
    meta jsonb,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: compactions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.compactions (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    session_id uuid NOT NULL,
    range_start jsonb,
    summary text,
    model text,
    token_count integer,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: config; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.config (
    key text NOT NULL,
    value jsonb NOT NULL,
    updated_at timestamp with time zone
);

--
-- Name: connections; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.connections (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    kind text NOT NULL,
    url text NOT NULL,
    key_hash text,
    config jsonb,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    key_ciphertext text,
    key_hint text,
    CONSTRAINT connections_kind_check CHECK ((kind = ANY (ARRAY['openai'::text, 'ollama'::text, 'mcp'::text, 'acp'::text])))
);

--
-- Name: credentials; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.credentials (
    user_id uuid NOT NULL,
    password_hash text NOT NULL,
    mfa jsonb,
    version integer DEFAULT 1 NOT NULL
);

--
-- Name: files; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.files (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    hash text,
    filename text NOT NULL,
    path text,
    content_status text DEFAULT 'pending'::text NOT NULL,
    meta jsonb,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    blob bytea,
    CONSTRAINT files_content_status_check CHECK ((content_status = ANY (ARRAY['pending'::text, 'processing'::text, 'ready'::text, 'error'::text])))
);

--
-- Name: folders; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.folders (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    parent_id uuid,
    name text NOT NULL,
    is_expanded boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: group_members; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.group_members (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    group_id uuid NOT NULL,
    user_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: groups; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.groups (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    parent_group_id uuid,
    user_id uuid NOT NULL,
    name text NOT NULL,
    description text,
    permissions jsonb,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    data jsonb,
    meta jsonb
);

--
-- Name: knowledge; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.knowledge (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    name text NOT NULL,
    description text,
    meta jsonb,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: knowledge_chunks; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.knowledge_chunks (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    file_id uuid NOT NULL,
    knowledge_id uuid NOT NULL,
    chunk_index integer NOT NULL,
    content text NOT NULL,
    embedding public.vector(384),
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: knowledge_directories; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.knowledge_directories (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    knowledge_id uuid NOT NULL,
    parent_id uuid,
    name text NOT NULL,
    user_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: knowledge_files; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.knowledge_files (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    knowledge_id uuid NOT NULL,
    file_id uuid NOT NULL,
    directory_id uuid,
    user_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: mcp_servers; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.mcp_servers (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    name text NOT NULL,
    transport text DEFAULT 'stdio'::text NOT NULL,
    command text,
    args jsonb,
    env jsonb,
    cwd text,
    url text,
    enabled boolean DEFAULT true NOT NULL,
    config jsonb,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: message_embeddings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.message_embeddings (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    message_id uuid NOT NULL,
    chat_id uuid NOT NULL,
    user_id uuid NOT NULL,
    kind text NOT NULL,
    content text NOT NULL,
    model text DEFAULT 'all-minilm'::text NOT NULL,
    embedding public.vector(384) NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: messages; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.messages (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    chat_id uuid NOT NULL,
    user_id uuid,
    parent_id uuid,
    role text NOT NULL,
    content jsonb,
    output jsonb,
    model_id text,
    files jsonb,
    sources jsonb,
    meta jsonb,
    usage jsonb,
    error jsonb,
    status_history jsonb,
    done boolean,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: models; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.models (
    id text NOT NULL,
    user_id uuid,
    base_model_id text,
    name text,
    meta jsonb,
    params jsonb,
    is_active boolean DEFAULT true NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: pending_approvals; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pending_approvals (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    session_id uuid NOT NULL,
    turn_id uuid,
    call_id text,
    user_id uuid NOT NULL,
    tool_name text NOT NULL,
    subject text,
    state_token text,
    status text DEFAULT 'pending'::text NOT NULL,
    decided_at timestamp with time zone,
    decided_by uuid,
    expires_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: prompt_history; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.prompt_history (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    prompt_id uuid NOT NULL,
    parent_id uuid,
    snapshot jsonb NOT NULL,
    user_id uuid NOT NULL,
    commit_message text,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: prompts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.prompts (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    command text NOT NULL,
    name text,
    content text NOT NULL,
    data jsonb,
    meta jsonb,
    is_active boolean DEFAULT true NOT NULL,
    version_id uuid,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: resource_pins; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.resource_pins (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    resource_type text NOT NULL,
    resource_id uuid NOT NULL,
    ordinal integer DEFAULT 0 NOT NULL,
    pinned_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT resource_pins_resource_type_check CHECK ((resource_type = ANY (ARRAY['chat'::text, 'folder'::text, 'note'::text, 'canvas'::text, 'artifact'::text])))
);

--
-- Name: resource_tags; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.resource_tags (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    resource_type text NOT NULL,
    resource_id uuid NOT NULL,
    tag_id uuid NOT NULL,
    user_id uuid NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT resource_tags_resource_type_check CHECK ((resource_type = ANY (ARRAY['chat'::text, 'note'::text, 'task'::text])))
);

--
-- Name: session_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.session_events (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    session_id uuid NOT NULL,
    seq bigint NOT NULL,
    kind text NOT NULL,
    payload jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.sessions (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid,
    token_hash text,
    refresh_token_hash text,
    data jsonb,
    expires_at timestamp with time zone NOT NULL,
    idle_timeout_sec integer,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: shared_chats; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.shared_chats (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    chat_id uuid NOT NULL,
    user_id uuid NOT NULL,
    title text,
    chat jsonb,
    share_mode text DEFAULT 'view'::text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT shared_chats_share_mode_check CHECK ((share_mode = ANY (ARRAY['view'::text, 'edit'::text])))
);

--
-- Name: tags; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.tags (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    name text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: tool_servers; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.tool_servers (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    name text NOT NULL,
    url text NOT NULL,
    config jsonb,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: users; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.users (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    email text NOT NULL,
    name text NOT NULL,
    role text DEFAULT 'pending'::text NOT NULL,
    profile_image_url text,
    settings jsonb,
    archived_at timestamp with time zone,
    CONSTRAINT users_role_check CHECK ((role = ANY (ARRAY['admin'::text, 'user'::text, 'pending'::text])))
);

--
-- Name: workspace_resources; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_resources (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    workspace_id uuid NOT NULL,
    path text NOT NULL,
    is_main boolean DEFAULT false NOT NULL,
    "position" integer DEFAULT 0 NOT NULL
);

--
-- Name: workspace_sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_sessions (
    seq bigint NOT NULL,
    workspace_id uuid NOT NULL,
    session_id uuid NOT NULL
);

--
-- Name: workspace_sessions_seq_seq; Type: SEQUENCE; Schema: public; Owner: -
--

CREATE SEQUENCE public.workspace_sessions_seq_seq
    START WITH 1
    INCREMENT BY 1
    NO MINVALUE
    NO MAXVALUE
    CACHE 1;

--
-- Name: workspace_sessions_seq_seq; Type: SEQUENCE OWNED BY; Schema: public; Owner: -
--

ALTER SEQUENCE public.workspace_sessions_seq_seq OWNED BY public.workspace_sessions.seq;

--
-- Name: workspaces; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspaces (
    id uuid DEFAULT gen_random_uuid() NOT NULL,
    user_id uuid NOT NULL,
    title text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL
);

--
-- Name: workspace_sessions seq; Type: DEFAULT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_sessions ALTER COLUMN seq SET DEFAULT nextval('public.workspace_sessions_seq_seq'::regclass);

--
-- Name: _sqlx_migrations _sqlx_migrations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public._sqlx_migrations
    ADD CONSTRAINT _sqlx_migrations_pkey PRIMARY KEY (version);

--
-- Name: access_grants access_grants_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.access_grants
    ADD CONSTRAINT access_grants_pkey PRIMARY KEY (id);

--
-- Name: access_grants access_grants_resource_type_resource_id_principal_type_prin_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.access_grants
    ADD CONSTRAINT access_grants_resource_type_resource_id_principal_type_prin_key UNIQUE (resource_type, resource_id, principal_type, principal_id, permission);

--
-- Name: api_keys api_keys_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.api_keys
    ADD CONSTRAINT api_keys_pkey PRIMARY KEY (id);

--
-- Name: aux_model_prefs aux_model_prefs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.aux_model_prefs
    ADD CONSTRAINT aux_model_prefs_pkey PRIMARY KEY (id);

--
-- Name: aux_model_prefs aux_model_prefs_user_id_task_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.aux_model_prefs
    ADD CONSTRAINT aux_model_prefs_user_id_task_key UNIQUE (user_id, task);

--
-- Name: chat_files chat_files_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chat_files
    ADD CONSTRAINT chat_files_pkey PRIMARY KEY (id);

--
-- Name: chats chats_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chats
    ADD CONSTRAINT chats_pkey PRIMARY KEY (id);

--
-- Name: chats chats_share_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chats
    ADD CONSTRAINT chats_share_id_key UNIQUE (share_id);

--
-- Name: compactions compactions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.compactions
    ADD CONSTRAINT compactions_pkey PRIMARY KEY (id);

--
-- Name: config config_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.config
    ADD CONSTRAINT config_pkey PRIMARY KEY (key);

--
-- Name: connections connections_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.connections
    ADD CONSTRAINT connections_pkey PRIMARY KEY (id);

--
-- Name: credentials credentials_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.credentials
    ADD CONSTRAINT credentials_pkey PRIMARY KEY (user_id);

--
-- Name: files files_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.files
    ADD CONSTRAINT files_pkey PRIMARY KEY (id);

--
-- Name: folders folders_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.folders
    ADD CONSTRAINT folders_pkey PRIMARY KEY (id);

--
-- Name: group_members group_members_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_members
    ADD CONSTRAINT group_members_pkey PRIMARY KEY (id);

--
-- Name: groups groups_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT groups_pkey PRIMARY KEY (id);

--
-- Name: knowledge_chunks knowledge_chunks_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_chunks
    ADD CONSTRAINT knowledge_chunks_pkey PRIMARY KEY (id);

--
-- Name: knowledge_directories knowledge_directories_knowledge_id_parent_id_name_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_directories
    ADD CONSTRAINT knowledge_directories_knowledge_id_parent_id_name_key UNIQUE (knowledge_id, parent_id, name);

--
-- Name: knowledge_directories knowledge_directories_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_directories
    ADD CONSTRAINT knowledge_directories_pkey PRIMARY KEY (id);

--
-- Name: knowledge_files knowledge_files_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_files
    ADD CONSTRAINT knowledge_files_pkey PRIMARY KEY (id);

--
-- Name: knowledge knowledge_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge
    ADD CONSTRAINT knowledge_pkey PRIMARY KEY (id);

--
-- Name: mcp_servers mcp_servers_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.mcp_servers
    ADD CONSTRAINT mcp_servers_pkey PRIMARY KEY (id);

--
-- Name: message_embeddings message_embeddings_message_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_embeddings
    ADD CONSTRAINT message_embeddings_message_id_key UNIQUE (message_id);

--
-- Name: message_embeddings message_embeddings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_embeddings
    ADD CONSTRAINT message_embeddings_pkey PRIMARY KEY (id);

--
-- Name: messages messages_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.messages
    ADD CONSTRAINT messages_pkey PRIMARY KEY (id);

--
-- Name: models models_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.models
    ADD CONSTRAINT models_pkey PRIMARY KEY (id);

--
-- Name: pending_approvals pending_approvals_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pending_approvals
    ADD CONSTRAINT pending_approvals_pkey PRIMARY KEY (id);

--
-- Name: prompt_history prompt_history_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prompt_history
    ADD CONSTRAINT prompt_history_pkey PRIMARY KEY (id);

--
-- Name: prompts prompts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prompts
    ADD CONSTRAINT prompts_pkey PRIMARY KEY (id);

--
-- Name: prompts prompts_user_id_command_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prompts
    ADD CONSTRAINT prompts_user_id_command_key UNIQUE (user_id, command);

--
-- Name: resource_pins resource_pins_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_pins
    ADD CONSTRAINT resource_pins_pkey PRIMARY KEY (id);

--
-- Name: resource_pins resource_pins_user_id_resource_type_resource_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_pins
    ADD CONSTRAINT resource_pins_user_id_resource_type_resource_id_key UNIQUE (user_id, resource_type, resource_id);

--
-- Name: resource_tags resource_tags_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_tags
    ADD CONSTRAINT resource_tags_pkey PRIMARY KEY (id);

--
-- Name: session_events session_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_events
    ADD CONSTRAINT session_events_pkey PRIMARY KEY (id);

--
-- Name: sessions sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_pkey PRIMARY KEY (id);

--
-- Name: shared_chats shared_chats_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shared_chats
    ADD CONSTRAINT shared_chats_pkey PRIMARY KEY (id);

--
-- Name: tags tags_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tags
    ADD CONSTRAINT tags_pkey PRIMARY KEY (id);

--
-- Name: tags tags_user_id_name_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tags
    ADD CONSTRAINT tags_user_id_name_key UNIQUE (user_id, name);

--
-- Name: tool_servers tool_servers_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tool_servers
    ADD CONSTRAINT tool_servers_pkey PRIMARY KEY (id);

--
-- Name: users users_email_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_email_key UNIQUE (email);

--
-- Name: users users_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);

--
-- Name: group_members ux_group_members_group_user; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_members
    ADD CONSTRAINT ux_group_members_group_user UNIQUE (group_id, user_id);

--
-- Name: workspace_resources workspace_resources_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_resources
    ADD CONSTRAINT workspace_resources_pkey PRIMARY KEY (id);

--
-- Name: workspace_sessions workspace_sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_sessions
    ADD CONSTRAINT workspace_sessions_pkey PRIMARY KEY (seq);

--
-- Name: workspace_sessions workspace_sessions_session_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_sessions
    ADD CONSTRAINT workspace_sessions_session_id_key UNIQUE (session_id);

--
-- Name: workspaces workspaces_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspaces
    ADD CONSTRAINT workspaces_pkey PRIMARY KEY (id);

--
-- Name: ix_access_grants_resource; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_access_grants_resource ON public.access_grants USING btree (resource_type, resource_id);

--
-- Name: ix_api_keys_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_api_keys_user_id ON public.api_keys USING btree (user_id);

--
-- Name: ix_aux_model_prefs_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_aux_model_prefs_user ON public.aux_model_prefs USING btree (user_id);

--
-- Name: ix_chat_files_chat; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_chat_files_chat ON public.chat_files USING btree (chat_id);

--
-- Name: ix_chat_files_file; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_chat_files_file ON public.chat_files USING btree (file_id);

--
-- Name: ix_chats_folder_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_chats_folder_id ON public.chats USING btree (folder_id);

--
-- Name: ix_chats_user_archived; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_chats_user_archived ON public.chats USING btree (user_id, archived_at);

--
-- Name: ix_chats_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_chats_user_id ON public.chats USING btree (user_id);

--
-- Name: ix_chats_user_updated; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_chats_user_updated ON public.chats USING btree (user_id, updated_at DESC);

--
-- Name: ix_compactions_session; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_compactions_session ON public.compactions USING btree (session_id);

--
-- Name: ix_connections_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_connections_user_id ON public.connections USING btree (user_id);

--
-- Name: ix_files_hash; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_files_hash ON public.files USING btree (hash);

--
-- Name: ix_files_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_files_user_id ON public.files USING btree (user_id);

--
-- Name: ix_folders_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_folders_user_id ON public.folders USING btree (user_id);

--
-- Name: ix_group_members_group; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_group_members_group ON public.group_members USING btree (group_id);

--
-- Name: ix_group_members_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_group_members_user ON public.group_members USING btree (user_id);

--
-- Name: ix_groups_parent; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_groups_parent ON public.groups USING btree (parent_group_id);

--
-- Name: ix_knowledge_chunks_embedding_hnsw; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_chunks_embedding_hnsw ON public.knowledge_chunks USING hnsw (embedding public.vector_cosine_ops);

--
-- Name: ix_knowledge_chunks_file; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_chunks_file ON public.knowledge_chunks USING btree (file_id);

--
-- Name: ix_knowledge_chunks_knowledge; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_chunks_knowledge ON public.knowledge_chunks USING btree (knowledge_id);

--
-- Name: ix_knowledge_dirs_knowledge; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_dirs_knowledge ON public.knowledge_directories USING btree (knowledge_id);

--
-- Name: ix_knowledge_dirs_parent; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_dirs_parent ON public.knowledge_directories USING btree (parent_id);

--
-- Name: ix_knowledge_files_directory; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_files_directory ON public.knowledge_files USING btree (directory_id);

--
-- Name: ix_knowledge_files_knowledge; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_files_knowledge ON public.knowledge_files USING btree (knowledge_id);

--
-- Name: ix_knowledge_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_knowledge_user_id ON public.knowledge USING btree (user_id);

--
-- Name: ix_mcp_servers_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_mcp_servers_user ON public.mcp_servers USING btree (user_id);

--
-- Name: ix_message_embeddings_chat; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_message_embeddings_chat ON public.message_embeddings USING btree (chat_id);

--
-- Name: ix_message_embeddings_embedding; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_message_embeddings_embedding ON public.message_embeddings USING hnsw (embedding public.vector_cosine_ops);

--
-- Name: ix_message_embeddings_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_message_embeddings_user ON public.message_embeddings USING btree (user_id);

--
-- Name: ix_messages_chat_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_messages_chat_created ON public.messages USING btree (chat_id, created_at);

--
-- Name: ix_messages_chat_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_messages_chat_id ON public.messages USING btree (chat_id);

--
-- Name: ix_messages_content_trgm; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_messages_content_trgm ON public.messages USING gin (((content)::text) public.gin_trgm_ops);

--
-- Name: ix_messages_parent_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_messages_parent_id ON public.messages USING btree (parent_id);

--
-- Name: ix_models_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_models_user_id ON public.models USING btree (user_id);

--
-- Name: ix_pending_approvals_session; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_pending_approvals_session ON public.pending_approvals USING btree (session_id);

--
-- Name: ix_pending_approvals_user_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_pending_approvals_user_status ON public.pending_approvals USING btree (user_id, status);

--
-- Name: ix_prompt_history_prompt; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_prompt_history_prompt ON public.prompt_history USING btree (prompt_id);

--
-- Name: ix_prompts_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_prompts_user_id ON public.prompts USING btree (user_id);

--
-- Name: ix_resource_pins_resource; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_resource_pins_resource ON public.resource_pins USING btree (resource_type, resource_id);

--
-- Name: ix_resource_pins_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_resource_pins_user ON public.resource_pins USING btree (user_id);

--
-- Name: ix_resource_tags_resource; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_resource_tags_resource ON public.resource_tags USING btree (resource_type, resource_id);

--
-- Name: ix_resource_tags_user_tag; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_resource_tags_user_tag ON public.resource_tags USING btree (user_id, tag_id);

--
-- Name: ix_session_events_session_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_session_events_session_created ON public.session_events USING btree (session_id, created_at);

--
-- Name: ix_session_events_session_seq; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX ix_session_events_session_seq ON public.session_events USING btree (session_id, seq);

--
-- Name: ix_sessions_expires; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_sessions_expires ON public.sessions USING btree (expires_at);

--
-- Name: ix_sessions_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_sessions_user_id ON public.sessions USING btree (user_id);

--
-- Name: ix_shared_chats_chat; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_shared_chats_chat ON public.shared_chats USING btree (chat_id);

--
-- Name: ix_tags_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_tags_user_id ON public.tags USING btree (user_id);

--
-- Name: ix_tool_servers_user_id; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_tool_servers_user_id ON public.tool_servers USING btree (user_id);

--
-- Name: ix_workspace_resources_workspace; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_workspace_resources_workspace ON public.workspace_resources USING btree (workspace_id);

--
-- Name: ix_workspace_sessions_workspace; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_workspace_sessions_workspace ON public.workspace_sessions USING btree (workspace_id);

--
-- Name: ix_workspaces_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX ix_workspaces_user ON public.workspaces USING btree (user_id);

--
-- Name: ux_knowledge_chunks_knowledge_file_index; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX ux_knowledge_chunks_knowledge_file_index ON public.knowledge_chunks USING btree (knowledge_id, file_id, chunk_index);

--
-- Name: ux_knowledge_directories_level_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX ux_knowledge_directories_level_name ON public.knowledge_directories USING btree (knowledge_id, COALESCE(parent_id, '00000000-0000-0000-0000-000000000000'::uuid), name);

--
-- Name: ux_knowledge_files_knowledge_file; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX ux_knowledge_files_knowledge_file ON public.knowledge_files USING btree (knowledge_id, file_id);

--
-- Name: api_keys api_keys_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.api_keys
    ADD CONSTRAINT api_keys_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: aux_model_prefs aux_model_prefs_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.aux_model_prefs
    ADD CONSTRAINT aux_model_prefs_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: chat_files chat_files_chat_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chat_files
    ADD CONSTRAINT chat_files_chat_id_fkey FOREIGN KEY (chat_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: chat_files chat_files_file_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chat_files
    ADD CONSTRAINT chat_files_file_id_fkey FOREIGN KEY (file_id) REFERENCES public.files(id) ON DELETE CASCADE;

--
-- Name: chat_files chat_files_message_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chat_files
    ADD CONSTRAINT chat_files_message_id_fkey FOREIGN KEY (message_id) REFERENCES public.messages(id) ON DELETE SET NULL;

--
-- Name: chat_files chat_files_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chat_files
    ADD CONSTRAINT chat_files_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: chats chats_folder_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chats
    ADD CONSTRAINT chats_folder_id_fkey FOREIGN KEY (folder_id) REFERENCES public.folders(id) ON DELETE SET NULL;

--
-- Name: chats chats_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.chats
    ADD CONSTRAINT chats_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: compactions compactions_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.compactions
    ADD CONSTRAINT compactions_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: connections connections_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.connections
    ADD CONSTRAINT connections_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: credentials credentials_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.credentials
    ADD CONSTRAINT credentials_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: files files_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.files
    ADD CONSTRAINT files_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: folders folders_parent_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.folders
    ADD CONSTRAINT folders_parent_id_fkey FOREIGN KEY (parent_id) REFERENCES public.folders(id) ON DELETE SET NULL;

--
-- Name: folders folders_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.folders
    ADD CONSTRAINT folders_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: group_members group_members_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_members
    ADD CONSTRAINT group_members_group_id_fkey FOREIGN KEY (group_id) REFERENCES public.groups(id) ON DELETE CASCADE;

--
-- Name: group_members group_members_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.group_members
    ADD CONSTRAINT group_members_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: groups groups_parent_group_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT groups_parent_group_id_fkey FOREIGN KEY (parent_group_id) REFERENCES public.groups(id) ON DELETE SET NULL;

--
-- Name: groups groups_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.groups
    ADD CONSTRAINT groups_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: knowledge_chunks knowledge_chunks_file_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_chunks
    ADD CONSTRAINT knowledge_chunks_file_id_fkey FOREIGN KEY (file_id) REFERENCES public.files(id) ON DELETE CASCADE;

--
-- Name: knowledge_chunks knowledge_chunks_knowledge_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_chunks
    ADD CONSTRAINT knowledge_chunks_knowledge_id_fkey FOREIGN KEY (knowledge_id) REFERENCES public.knowledge(id) ON DELETE CASCADE;

--
-- Name: knowledge_directories knowledge_directories_knowledge_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_directories
    ADD CONSTRAINT knowledge_directories_knowledge_id_fkey FOREIGN KEY (knowledge_id) REFERENCES public.knowledge(id) ON DELETE CASCADE;

--
-- Name: knowledge_directories knowledge_directories_parent_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_directories
    ADD CONSTRAINT knowledge_directories_parent_id_fkey FOREIGN KEY (parent_id) REFERENCES public.knowledge_directories(id) ON DELETE CASCADE;

--
-- Name: knowledge_directories knowledge_directories_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_directories
    ADD CONSTRAINT knowledge_directories_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: knowledge_files knowledge_files_directory_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_files
    ADD CONSTRAINT knowledge_files_directory_id_fkey FOREIGN KEY (directory_id) REFERENCES public.knowledge_directories(id) ON DELETE SET NULL;

--
-- Name: knowledge_files knowledge_files_file_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_files
    ADD CONSTRAINT knowledge_files_file_id_fkey FOREIGN KEY (file_id) REFERENCES public.files(id) ON DELETE CASCADE;

--
-- Name: knowledge_files knowledge_files_knowledge_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_files
    ADD CONSTRAINT knowledge_files_knowledge_id_fkey FOREIGN KEY (knowledge_id) REFERENCES public.knowledge(id) ON DELETE CASCADE;

--
-- Name: knowledge_files knowledge_files_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge_files
    ADD CONSTRAINT knowledge_files_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: knowledge knowledge_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.knowledge
    ADD CONSTRAINT knowledge_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: mcp_servers mcp_servers_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.mcp_servers
    ADD CONSTRAINT mcp_servers_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: message_embeddings message_embeddings_chat_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_embeddings
    ADD CONSTRAINT message_embeddings_chat_id_fkey FOREIGN KEY (chat_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: message_embeddings message_embeddings_message_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_embeddings
    ADD CONSTRAINT message_embeddings_message_id_fkey FOREIGN KEY (message_id) REFERENCES public.messages(id) ON DELETE CASCADE;

--
-- Name: message_embeddings message_embeddings_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.message_embeddings
    ADD CONSTRAINT message_embeddings_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: messages messages_chat_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.messages
    ADD CONSTRAINT messages_chat_id_fkey FOREIGN KEY (chat_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: messages messages_parent_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.messages
    ADD CONSTRAINT messages_parent_id_fkey FOREIGN KEY (parent_id) REFERENCES public.messages(id) ON DELETE SET NULL;

--
-- Name: messages messages_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.messages
    ADD CONSTRAINT messages_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE SET NULL;

--
-- Name: models models_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.models
    ADD CONSTRAINT models_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: pending_approvals pending_approvals_decided_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pending_approvals
    ADD CONSTRAINT pending_approvals_decided_by_fkey FOREIGN KEY (decided_by) REFERENCES public.users(id) ON DELETE SET NULL;

--
-- Name: pending_approvals pending_approvals_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pending_approvals
    ADD CONSTRAINT pending_approvals_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: pending_approvals pending_approvals_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pending_approvals
    ADD CONSTRAINT pending_approvals_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: prompt_history prompt_history_parent_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prompt_history
    ADD CONSTRAINT prompt_history_parent_id_fkey FOREIGN KEY (parent_id) REFERENCES public.prompt_history(id) ON DELETE SET NULL;

--
-- Name: prompt_history prompt_history_prompt_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prompt_history
    ADD CONSTRAINT prompt_history_prompt_id_fkey FOREIGN KEY (prompt_id) REFERENCES public.prompts(id) ON DELETE CASCADE;

--
-- Name: prompt_history prompt_history_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prompt_history
    ADD CONSTRAINT prompt_history_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: prompts prompts_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.prompts
    ADD CONSTRAINT prompts_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: resource_pins resource_pins_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_pins
    ADD CONSTRAINT resource_pins_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: resource_tags resource_tags_tag_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_tags
    ADD CONSTRAINT resource_tags_tag_id_fkey FOREIGN KEY (tag_id) REFERENCES public.tags(id) ON DELETE CASCADE;

--
-- Name: resource_tags resource_tags_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_tags
    ADD CONSTRAINT resource_tags_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: session_events session_events_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.session_events
    ADD CONSTRAINT session_events_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: sessions sessions_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.sessions
    ADD CONSTRAINT sessions_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: shared_chats shared_chats_chat_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shared_chats
    ADD CONSTRAINT shared_chats_chat_id_fkey FOREIGN KEY (chat_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: shared_chats shared_chats_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.shared_chats
    ADD CONSTRAINT shared_chats_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: tags tags_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tags
    ADD CONSTRAINT tags_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: tool_servers tool_servers_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.tool_servers
    ADD CONSTRAINT tool_servers_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- Name: workspace_resources workspace_resources_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_resources
    ADD CONSTRAINT workspace_resources_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.workspaces(id) ON DELETE CASCADE;

--
-- Name: workspace_sessions workspace_sessions_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_sessions
    ADD CONSTRAINT workspace_sessions_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.chats(id) ON DELETE CASCADE;

--
-- Name: workspace_sessions workspace_sessions_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_sessions
    ADD CONSTRAINT workspace_sessions_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.workspaces(id) ON DELETE CASCADE;

--
-- Name: workspaces workspaces_user_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspaces
    ADD CONSTRAINT workspaces_user_id_fkey FOREIGN KEY (user_id) REFERENCES public.users(id) ON DELETE CASCADE;

--
-- PostgreSQL database dump complete
--
