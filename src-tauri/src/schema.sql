CREATE TABLE entries(
 id INTEGER PRIMARY KEY,
 kind TEXT NOT NULL CHECK(kind IN ('manual','source','note','review','link','search','audit','task')),
 body TEXT NOT NULL CHECK(json_valid(body)),
 created TEXT NOT NULL
);
CREATE INDEX entries_kind ON entries(kind,id);
