-- The last change of an item's date taken (taken/change.rs), which Put back undoes: one step, the latest.
--
-- before_*: the date the item showed before the change, its offset and its source, for Put back and the details.
-- undo: how the change is undone, JSON of taken::change::Undo: what was written into the file, or, for a date Shoebox
-- keeps, why and the date it kept before.
-- file_*: the file's own date by the rules (taken.rs), as Shoebox left it; read again as another, another program
-- changed it, and the change can no longer be put back.
-- kept_*: the date Shoebox keeps in place of the file's, for a file it does not write into.
create table taken_change (
    item_id integer primary key references item (id) on delete cascade,
    before_local_ms integer not null,
    before_offset_minutes integer,
    before_source text not null,
    undo text not null,
    file_local_ms integer not null,
    file_offset_minutes integer,
    file_source text not null,
    kept_local_ms integer,
    kept_offset_minutes integer
);
