-- Reopen the package cutover once so startup moves retired handler `std.code` pins to the newest
-- inline_code std release and recomputes the affected revision digests.
UPDATE package_cutover_state SET completed = 0, completed_at = NULL WHERE id = 1;
