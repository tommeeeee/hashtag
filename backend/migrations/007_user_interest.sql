-- Gender interest: which gender(s) a user is interested in meeting.
-- Values: 'male', 'female', 'both' (NULL = unspecified). Matching gates
-- candidates by this field; seeded users default to opposite-gender.
ALTER TABLE users ADD COLUMN IF NOT EXISTS interested_in VARCHAR(16);