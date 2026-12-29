-- The rotation of a photo that Shoebox keeps (rotation/mod.rs), in quarter turns clockwise, 0 to 3, laid over its
-- file's own: for a file it does not write into. `width`, `height` and `aspect_milli` have it applied; `orientation`
-- stays the file's.
alter table item add column kept_rotation integer not null default 0;
