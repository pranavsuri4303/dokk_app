-- Wave A (S4): pgvector semantic search over session messages.
-- Forward-only; additive. One embedding per message, with chat/user/kind/content
-- denormalized so semantic retrieval is scoped to the caller and builds excerpts
-- without joining the live message table.

CREATE TABLE message_embeddings (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    message_id  uuid NOT NULL UNIQUE REFERENCES messages(id) ON DELETE CASCADE,
    chat_id     uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind        text NOT NULL,
    content     text NOT NULL,
    model       text NOT NULL DEFAULT 'all-minilm',
    embedding   vector(384) NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX ix_message_embeddings_user ON message_embeddings(user_id);
CREATE INDEX ix_message_embeddings_chat ON message_embeddings(chat_id);
CREATE INDEX ix_message_embeddings_embedding ON message_embeddings
    USING hnsw (embedding vector_cosine_ops);
