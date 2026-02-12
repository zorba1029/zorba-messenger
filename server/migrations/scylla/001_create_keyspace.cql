-- Create messenger keyspace
-- In production, use NetworkTopologyStrategy with appropriate replication
CREATE KEYSPACE IF NOT EXISTS messenger
WITH replication = {'class': 'SimpleStrategy', 'replication_factor': 1};
