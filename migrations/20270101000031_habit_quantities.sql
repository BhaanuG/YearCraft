ALTER TABLE habits ADD COLUMN quantity_target integer CHECK(quantity_target BETWEEN 1 AND 1000000),
 ADD COLUMN unit text CHECK(length(unit) BETWEEN 1 AND 24),
 ADD CONSTRAINT paired_target CHECK((unit IS NULL)=(quantity_target IS NULL));
ALTER TABLE habit_logs ADD COLUMN quantity integer CHECK(quantity BETWEEN 0 AND 1000000),
 ADD COLUMN quantity_target integer, ADD COLUMN unit text;
