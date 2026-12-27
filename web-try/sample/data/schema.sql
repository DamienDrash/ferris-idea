-- The tables of the bookshop (SQLite).
CREATE TABLE books (
    isbn      TEXT PRIMARY KEY,
    title     TEXT NOT NULL,
    author    TEXT NOT NULL,
    price     INTEGER NOT NULL CHECK (price >= 0), -- in cents
    published TEXT NOT NULL
);

CREATE TABLE orders (
    id       INTEGER PRIMARY KEY,
    customer TEXT NOT NULL,
    day      TEXT NOT NULL
);

CREATE TABLE order_lines (
    order_id INTEGER NOT NULL REFERENCES orders (id),
    isbn     TEXT NOT NULL REFERENCES books (isbn),
    amount   INTEGER NOT NULL DEFAULT 1
);
