-- Edits used to be saved in the library and wait to be written into the file. Saving now writes
-- the file, so a library that still has some waiting lists them once when it opens.
INSERT INTO table_setting (name, value)
SELECT 'list_waiting_edits', 1
WHERE EXISTS (SELECT 1 FROM user_tag WHERE dirty_on_disk = 1 AND field NOT IN ('mix', 'subgenre'))
   OR EXISTS (SELECT 1 FROM user_artwork WHERE dirty_on_disk = 1);
