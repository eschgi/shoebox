-- Duplicates (duplicates/): what is the same byte for byte, and which photos and videos look alike.

-- The SHA-256 of the file's bytes, taken only of a file whose size another one in the library shares; hashed_stamp is
-- the stamp it was taken at (with sha256 null: the file could not be read then). A stamp that changed asks again.
alter table item add column sha256 blob;
alter table item add column hashed_stamp integer;
alter table file add column sha256 blob;
alter table file add column hashed_stamp integer;

create index item_sha256 on item (sha256) where sha256 is not null;
create index file_sha256 on file (sha256) where sha256 is not null;

-- What an item looks like to the image embedder (duplicates/embedding.rs), from its grid thumbnail: 1024 signed bytes,
-- compared by their cosine. An empty vector: the item has no thumbnail to look at. model: the embedder's number, so
-- that a new one computes them again. compared: 1 once the item was compared with every other item compared before it.
create table item_embedding (
    item_id integer primary key references item (id) on delete cascade,
    stamp integer not null,
    model integer not null,
    vector blob not null,
    compared integer not null default 0
);

create index item_embedding_to_compare on item_embedding (item_id) where compared = 0;

-- Two items that look alike, the smaller id first, and how far apart they are (1 - their cosine). Kept up to the
-- loosest setting; the page shows those within the setting's distance.
create table similar_pair (
    first_id integer not null references item (id) on delete cascade,
    second_id integer not null references item (id) on delete cascade,
    distance real not null,
    primary key (first_id, second_id)
) without rowid;

create index similar_pair_second on similar_pair (second_id);

-- Two duplicates the user said to keep both of: never shown together again. An item by its id, a file by its id made
-- negative, the smaller key first. Ids are never used again, so a row whose item or file has gone is merely unused.
create table duplicate_dismissed (
    first_key integer not null,
    second_key integer not null,
    primary key (first_key, second_key)
) without rowid;
