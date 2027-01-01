-- Birth-place lookup data is intentionally local: birth details are not sent to
-- a third-party geocoder. Clients submit a place id; coordinates and IANA zones
-- always come from this catalog.
INSERT INTO records (kind, id, owner, peer, data) VALUES
('birth_place', 'bangkok-th', 'system', '', '{"id":"bangkok-th","city":"Bangkok","country":"Thailand","latitude":13.7563,"longitude":100.5018,"time_zone":"Asia/Bangkok","aliases":["กรุงเทพ","Krung Thep"]}'),
('birth_place', 'chiang-mai-th', 'system', '', '{"id":"chiang-mai-th","city":"Chiang Mai","country":"Thailand","latitude":18.7883,"longitude":98.9853,"time_zone":"Asia/Bangkok","aliases":["เชียงใหม่"]}'),
('birth_place', 'phuket-th', 'system', '', '{"id":"phuket-th","city":"Phuket","country":"Thailand","latitude":7.8804,"longitude":98.3923,"time_zone":"Asia/Bangkok","aliases":["ภูเก็ต"]}'),
('birth_place', 'khon-kaen-th', 'system', '', '{"id":"khon-kaen-th","city":"Khon Kaen","country":"Thailand","latitude":16.4419,"longitude":102.8350,"time_zone":"Asia/Bangkok","aliases":["ขอนแก่น"]}'),
('birth_place', 'singapore-sg', 'system', '', '{"id":"singapore-sg","city":"Singapore","country":"Singapore","latitude":1.3521,"longitude":103.8198,"time_zone":"Asia/Singapore","aliases":["สิงคโปร์"]}'),
('birth_place', 'tokyo-jp', 'system', '', '{"id":"tokyo-jp","city":"Tokyo","country":"Japan","latitude":35.6762,"longitude":139.6503,"time_zone":"Asia/Tokyo","aliases":["โตเกียว"]}'),
('birth_place', 'london-gb', 'system', '', '{"id":"london-gb","city":"London","country":"United Kingdom","latitude":51.5072,"longitude":-0.1276,"time_zone":"Europe/London","aliases":["ลอนดอน"]}'),
('birth_place', 'new-york-us', 'system', '', '{"id":"new-york-us","city":"New York","country":"United States","latitude":40.7128,"longitude":-74.0060,"time_zone":"America/New_York","aliases":["New York City","NYC"]}'),
('birth_place', 'los-angeles-us', 'system', '', '{"id":"los-angeles-us","city":"Los Angeles","country":"United States","latitude":34.0522,"longitude":-118.2437,"time_zone":"America/Los_Angeles","aliases":["LA"]}'),
('birth_place', 'sydney-au', 'system', '', '{"id":"sydney-au","city":"Sydney","country":"Australia","latitude":-33.8688,"longitude":151.2093,"time_zone":"Australia/Sydney","aliases":[]}'),
('birth_place', 'paris-fr', 'system', '', '{"id":"paris-fr","city":"Paris","country":"France","latitude":48.8566,"longitude":2.3522,"time_zone":"Europe/Paris","aliases":["ปารีส"]}')
ON CONFLICT (kind, id) DO NOTHING;
