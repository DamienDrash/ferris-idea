-- What stands in the tables when the page is opened. All of it is invented.
INSERT INTO books VALUES
    ('979-0-01', 'The Tin Lighthouse',   'Orla Fennimore', 1899, '2026-03-12'),
    ('979-0-02', 'Maps of Rain',         'Teodor Quill',   2450, '2026-09-01'),
    ('979-0-03', 'A Year of Bread',      'Isa Marrowby',   3200, '2025-11-20'),
    ('979-0-04', 'The Clockmaker''s Dog', 'Orla Fennimore', 1250, '2024-05-02'),
    ('979-0-05', 'Small Boats, Big Sea', 'Wim Astergaard', 1575, '2026-06-18'),
    ('979-0-06', 'Letters from Platform Nine', 'Teodor Quill', 990, '2023-10-10');

INSERT INTO orders VALUES
    (1, 'Mirelle', '2026-10-28'),
    (2, 'Bram',    '2026-11-02'),
    (3, 'Yuna',    '2026-11-09'),
    (4, 'Mirelle', '2026-11-15'),
    (5, 'Casper',  '2026-11-21'),
    (6, 'Bram',    '2026-11-30'),
    (7, 'Odile',   '2026-12-04'),
    (8, 'Yuna',    '2026-12-11');

INSERT INTO order_lines VALUES
    (1, '979-0-01', 1), (1, '979-0-03', 2),
    (2, '979-0-02', 3),
    (3, '979-0-02', 1), (3, '979-0-05', 1),
    (4, '979-0-01', 2), (4, '979-0-02', 2),
    (5, '979-0-04', 1),
    (6, '979-0-03', 1), (6, '979-0-02', 1),
    (7, '979-0-01', 4), (7, '979-0-05', 2),
    (8, '979-0-03', 1), (8, '979-0-01', 1);
