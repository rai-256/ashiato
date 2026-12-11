-- ST38: 種類の表・論理ソースの種類・欄の表・宣言と承認・最初の承認（design D1・D2・D4・D5・D6・D20）。
-- 2 回当てても落ちない・本人の状態を上書きしない形。取引は適用する側が持つ。
-- 行は消さない（承認と宣言は取り消し・見送りを時刻で足すだけ）。

-- ------------------------------------------------------------------ 1. 種類の表（D1）
CREATE TABLE IF NOT EXISTS core.data_kind (
  id           smallint    PRIMARY KEY,
  name         text        NOT NULL UNIQUE CHECK (name ~ '^[a-z0-9-]+$'),
  display_name text        NOT NULL CHECK (length(display_name) > 0),
  field_only   boolean     NOT NULL DEFAULT false,
  user_id      uuid        NOT NULL,
  created_at   timestamptz NOT NULL DEFAULT now()
);

-- 本体の種類も今の利用者（欄・宣言・承認と同じ nil）に属する（spec data-sensitivity「利用者識別子を持たせる」。D23（仮））
INSERT INTO core.data_kind (id, user_id, name, display_name, field_only)
SELECT id, '00000000-0000-0000-0000-000000000000'::uuid, name, display_name, field_only FROM (VALUES
  (1,  'location',        '位置',                     false),
  (2,  'stay',            '滞在',                     false),
  (3,  'place',           '場所',                     false),
  (4,  'app-usage',       'アプリ利用',               false),
  (5,  'window',          'ウィンドウ（題名）',       false),
  (6,  'browser-history', 'ブラウザ履歴（URL）',      false),
  (7,  'health',          '健康',                     false),
  (8,  'search-watch',    '検索・視聴の履歴',         false),
  (9,  'operation',       '稼働状況',                 false),
  (10, 'photo',           '写真',                     false),
  (11, 'video',           '動画',                     false),
  (12, 'photo-location',  '写真の位置',               true),
  (13, 'screenshot',      'スクリーンショット',       false),
  (14, 'subjective',      '主観',                     false),
  (15, 'attribute',       '個人属性',                 false),
  (16, 'person',          '人物',                     false),
  (17, 'unclassified',    '未分類',                   false)
) AS k(id, name, display_name, field_only)
ON CONFLICT (id) DO NOTHING;

-- 前の形（user_id が空を許し、空のまま入れていた）を当てた DB へ当て直したとき、上の 2 文は何もしない
-- （表はある・行もある）。空の user_id を今の利用者で埋めてから必須にする（review/code.md R15）。
-- 番号・名前・欄だけの印は変えないので、種類の門（下の data_kind_guard）にも当たらない。
UPDATE core.data_kind SET user_id = '00000000-0000-0000-0000-000000000000'::uuid WHERE user_id IS NULL;
ALTER TABLE core.data_kind ALTER COLUMN user_id SET NOT NULL;

-- 種類の名前・番号・欄だけの印は変えない（衛星向けの契約の版 1 に固まる）。表示名は変えられる。行は消さない。
CREATE OR REPLACE FUNCTION core.data_kind_guard() RETURNS trigger AS $fn$
BEGIN
  IF TG_OP = 'UPDATE' THEN
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.name IS DISTINCT FROM OLD.name
       OR NEW.field_only IS DISTINCT FROM OLD.field_only THEN
      RAISE EXCEPTION '種類の番号・名前・欄だけの印は変えられない（%）', OLD.name;
    END IF;
    RETURN NEW;
  END IF;
  RAISE EXCEPTION '種類の行は消せない（ST38 / design D1）';
END;
$fn$ LANGUAGE plpgsql;
DROP TRIGGER IF EXISTS data_kind_guard ON core.data_kind;
CREATE TRIGGER data_kind_guard
  BEFORE UPDATE OR DELETE ON core.data_kind
  FOR EACH ROW EXECUTE FUNCTION core.data_kind_guard();
DROP TRIGGER IF EXISTS data_kind_no_truncate ON core.data_kind;
CREATE TRIGGER data_kind_no_truncate
  BEFORE TRUNCATE ON core.data_kind
  FOR EACH STATEMENT EXECUTE FUNCTION core.data_kind_guard();

-- ------------------------------------------------------------------ 2. 論理ソースの種類（D2）
ALTER TABLE core.source ADD COLUMN IF NOT EXISTS kind_id smallint REFERENCES core.data_kind(id);

-- 挿入で空なら未分類を入れる。欄だけの種類（photo-location）は指せない。空にする更新は NOT NULL が断る。
CREATE OR REPLACE FUNCTION core.source_kind_fill() RETURNS trigger AS $fn$
BEGIN
  IF NEW.kind_id IS NULL AND TG_OP = 'INSERT' THEN
    SELECT id INTO NEW.kind_id FROM core.data_kind WHERE name = 'unclassified';
  END IF;
  IF NEW.kind_id IS NOT NULL AND EXISTS (
       SELECT 1 FROM core.data_kind WHERE id = NEW.kind_id AND field_only) THEN
    RAISE EXCEPTION '欄だけの種類は論理ソースの種類にできない（%）', NEW.logical_source;
  END IF;
  RETURN NEW;
END;
$fn$ LANGUAGE plpgsql;
DROP TRIGGER IF EXISTS source_kind_fill ON core.source;
CREATE TRIGGER source_kind_fill
  BEFORE INSERT OR UPDATE OF kind_id ON core.source
  FOR EACH ROW EXECUTE FUNCTION core.source_kind_fill();

-- 27 本の割当て。空の行だけ（本人が選び直した種類を戻さない）
UPDATE core.source s
   SET kind_id = k.id
  FROM (VALUES
    ('c01-location', 'location'), ('c03-timeline-move', 'location'), ('c03-timeline-route', 'location'),
    ('c03-timeline-signal', 'location'), ('c03-legacy-location', 'location'), ('c03-legacy-activity', 'location'),
    ('s01-stay', 'stay'), ('c03-timeline-visit', 'stay'), ('c03-legacy-visit', 'stay'),
    ('s01-place', 'place'),
    ('c01-app-usage', 'app-usage'), ('c01-app-usage-rollup', 'app-usage'),
    ('c02-window', 'window'),
    ('c02-browser-history', 'browser-history'),
    ('c03-youtube-watch', 'search-watch'), ('c03-youtube-search', 'search-watch'),
    ('c03-chrome-history', 'search-watch'), ('c03-myactivity-youtube', 'search-watch'),
    ('c01-clock', 'operation'), ('c01-health-permission', 'operation'), ('s01-archive-inbox', 'operation'),
    ('c01-photo', 'photo'), ('c01-image', 'photo'),
    ('c01-video', 'video'),
    ('c01-screenshot', 'screenshot'),
    ('s01-feeling', 'subjective'),
    ('s01-attribute', 'attribute')
  ) AS m(logical_source, kind) JOIN core.data_kind k ON k.name = m.kind
 WHERE s.logical_source = m.logical_source AND s.kind_id IS NULL;

-- 実行時に足されたマイアクティビティの製品は、表示名の製品名で（完全一致）。空の行だけ
UPDATE core.source s
   SET kind_id = k.id
  FROM core.data_kind k
 WHERE s.kind_id IS NULL
   AND starts_with(s.logical_source, 'c03-myactivity-')  -- kinds.rs の REASSIGNABLE_PREFIX と同じ前置き（review/code.md R31）
   AND starts_with(s.display_name, 'マイアクティビティ: ')
   AND substr(s.display_name, length('マイアクティビティ: ') + 1) IN ('YouTube', '検索', 'Search', 'Google 検索', 'Chrome')
   AND k.name = 'search-watch';

-- 残った空の行は未分類で埋めてから必須にする（埋めずに必須にすると移行が落ち、サーバが起動しない）
UPDATE core.source s
   SET kind_id = k.id
  FROM core.data_kind k
 WHERE s.kind_id IS NULL AND k.name = 'unclassified';
ALTER TABLE core.source ALTER COLUMN kind_id SET NOT NULL;

-- ------------------------------------------------------------------ 3. 種類をまたぐ欄（D6・D20）
CREATE TABLE IF NOT EXISTS core.kind_field (
  id             smallint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id        uuid     NOT NULL,
  source_pattern text     NOT NULL CHECK (length(source_pattern) > 0),
  part           text     NOT NULL CHECK (part IN ('parsed', 'raw')),
  path           text     NOT NULL CHECK (length(path) > 0),
  field_kind_id  smallint NOT NULL REFERENCES core.data_kind(id)
);
CREATE UNIQUE INDEX IF NOT EXISTS kind_field_unique ON core.kind_field (source_pattern, part, path);

INSERT INTO core.kind_field (user_id, source_pattern, part, path, field_kind_id)
SELECT '00000000-0000-0000-0000-000000000000'::uuid, f.source_pattern, f.part, f.path, k.id
  FROM (
    SELECT s.source_pattern, f.part, f.path, 'photo-location' AS kind
      FROM (VALUES ('c01-photo'), ('c01-image'), ('c01-screenshot')) AS s(source_pattern),
           (VALUES ('parsed', 'lat'), ('parsed', 'lon'), ('raw', 'exif.GPS*'), ('raw', 'exif.Xmp'),
                   ('raw', 'store.latitude'), ('raw', 'store.longitude')) AS f(part, path)
    UNION ALL
    SELECT 'c01-video', f.part, f.path, 'photo-location'
      FROM (VALUES ('parsed', 'lat'), ('parsed', 'lon'), ('raw', 'container.LOCATION'),
                   ('raw', 'store.latitude'), ('raw', 'store.longitude')) AS f(part, path)
    UNION ALL
    SELECT s.source_pattern, f.part, f.path, 'location'
      FROM (VALUES ('c03-myactivity-*'), ('c03-youtube-*'), ('c03-chrome-history')) AS s(source_pattern),
           (VALUES ('raw', 'locationInfos'), ('raw', '*#coords'), ('parsed', '*#coords')) AS f(part, path)
  ) AS f(source_pattern, part, path, kind)
  JOIN core.data_kind k ON k.name = f.kind
 WHERE NOT EXISTS (
   SELECT 1 FROM core.kind_field x
    WHERE x.source_pattern = f.source_pattern AND x.part = f.part AND x.path = f.path);

-- ------------------------------------------------------------------ 4. 宣言と承認（D4）
CREATE TABLE IF NOT EXISTS core.satellite_declaration (
  id               uuid        PRIMARY KEY,
  user_id          uuid        NOT NULL,
  satellite_id     uuid        NOT NULL REFERENCES core.satellite(id),
  kind_id          smallint    NOT NULL REFERENCES core.data_kind(id),
  direction        text        NOT NULL CHECK (direction IN ('read', 'write')),
  origin           text        CHECK (origin IN ('collected', 'authored', 'derived')),
  declared_at      timestamptz NOT NULL,
  withdrawn_at     timestamptz,
  withdrawn_reason text        CHECK (withdrawn_reason IN ('undeclared', 'removed')),
  dismissed_at     timestamptz,
  CHECK (direction = 'write' OR origin IS NULL),
  CHECK ((withdrawn_at IS NULL) = (withdrawn_reason IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS satellite_declaration_live
  ON core.satellite_declaration (satellite_id, kind_id, direction) WHERE withdrawn_at IS NULL;

CREATE TABLE IF NOT EXISTS core.satellite_approval (
  id             uuid        PRIMARY KEY,
  user_id        uuid        NOT NULL,
  satellite_id   uuid        NOT NULL REFERENCES core.satellite(id),
  kind_id        smallint    NOT NULL REFERENCES core.data_kind(id),
  direction      text        NOT NULL CHECK (direction IN ('read', 'write')),
  granted_at     timestamptz NOT NULL,
  initial        boolean     NOT NULL DEFAULT false,
  revoked_at     timestamptz,
  revoked_reason text        CHECK (revoked_reason IN ('person', 'undeclared', 'removed')),
  CHECK ((revoked_at IS NULL) = (revoked_reason IS NULL))
);
CREATE UNIQUE INDEX IF NOT EXISTS satellite_approval_live
  ON core.satellite_approval (satellite_id, kind_id, direction) WHERE revoked_at IS NULL;

-- 行は消さない。UPDATE は空の欄（withdrawn_* / dismissed_at / revoked_*）を埋めることだけ許す。
CREATE OR REPLACE FUNCTION core.satellite_declaration_guard() RETURNS trigger AS $fn$
BEGIN
  IF TG_OP = 'UPDATE' THEN
    IF (NEW.id, NEW.user_id, NEW.satellite_id, NEW.kind_id, NEW.direction, NEW.origin, NEW.declared_at)
         IS DISTINCT FROM
       (OLD.id, OLD.user_id, OLD.satellite_id, OLD.kind_id, OLD.direction, OLD.origin, OLD.declared_at)
       OR (OLD.withdrawn_at IS NOT NULL AND NEW.withdrawn_at IS DISTINCT FROM OLD.withdrawn_at)
       OR (OLD.withdrawn_reason IS NOT NULL AND NEW.withdrawn_reason IS DISTINCT FROM OLD.withdrawn_reason)
       OR (OLD.dismissed_at IS NOT NULL AND NEW.dismissed_at IS DISTINCT FROM OLD.dismissed_at) THEN
      RAISE EXCEPTION '宣言の行は、空の欄を埋めることしかできない（ST38 / design D4）';
    END IF;
    RETURN NEW;
  END IF;
  RAISE EXCEPTION '宣言の行は消せない（ST38 / design D4）';
END;
$fn$ LANGUAGE plpgsql;
DROP TRIGGER IF EXISTS satellite_declaration_guard ON core.satellite_declaration;
CREATE TRIGGER satellite_declaration_guard
  BEFORE UPDATE OR DELETE ON core.satellite_declaration
  FOR EACH ROW EXECUTE FUNCTION core.satellite_declaration_guard();
DROP TRIGGER IF EXISTS satellite_declaration_no_truncate ON core.satellite_declaration;
CREATE TRIGGER satellite_declaration_no_truncate
  BEFORE TRUNCATE ON core.satellite_declaration
  FOR EACH STATEMENT EXECUTE FUNCTION core.satellite_declaration_guard();

CREATE OR REPLACE FUNCTION core.satellite_approval_guard() RETURNS trigger AS $fn$
BEGIN
  IF TG_OP = 'UPDATE' THEN
    IF (NEW.id, NEW.user_id, NEW.satellite_id, NEW.kind_id, NEW.direction, NEW.granted_at, NEW.initial)
         IS DISTINCT FROM
       (OLD.id, OLD.user_id, OLD.satellite_id, OLD.kind_id, OLD.direction, OLD.granted_at, OLD.initial)
       OR (OLD.revoked_at IS NOT NULL AND NEW.revoked_at IS DISTINCT FROM OLD.revoked_at)
       OR (OLD.revoked_reason IS NOT NULL AND NEW.revoked_reason IS DISTINCT FROM OLD.revoked_reason) THEN
      RAISE EXCEPTION '承認の行は、空の欄を埋めることしかできない（ST38 / design D4）';
    END IF;
    RETURN NEW;
  END IF;
  RAISE EXCEPTION '承認の行は消せない（ST38 / design D4）';
END;
$fn$ LANGUAGE plpgsql;
DROP TRIGGER IF EXISTS satellite_approval_guard ON core.satellite_approval;
CREATE TRIGGER satellite_approval_guard
  BEFORE UPDATE OR DELETE ON core.satellite_approval
  FOR EACH ROW EXECUTE FUNCTION core.satellite_approval_guard();
DROP TRIGGER IF EXISTS satellite_approval_no_truncate ON core.satellite_approval;
CREATE TRIGGER satellite_approval_no_truncate
  BEFORE TRUNCATE ON core.satellite_approval
  FOR EACH STATEMENT EXECUTE FUNCTION core.satellite_approval_guard();

-- ------------------------------------------------------------------ 5. 最初の承認（D5）。印を見て 1 回だけ
CREATE TABLE IF NOT EXISTS core.initial_approval_applied (
  id         smallint    PRIMARY KEY CHECK (id = 1),
  applied_at timestamptz NOT NULL
);

DO $initial$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM core.initial_approval_applied) THEN
    -- 最初の 2 つの AI の行（ST29 の版が入れる）が欠けていると、下の JOIN が黙って行を減らし、印だけが入る。落とす（review/code.md R24）
    IF (SELECT count(*) FROM core.satellite
         WHERE identifier IN ('ashiato.ai-external', 'ashiato.ai-local')) <> 2 THEN
      RAISE EXCEPTION '最初の 2 つの AI の衛星の行が無いので、最初の承認を入れられない（ST38 / design D5）';
    END IF;
    INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at, initial)
    SELECT gen_random_uuid(), '00000000-0000-0000-0000-000000000000'::uuid, s.id, k.id, 'read', now(), true
      FROM (VALUES
        ('ashiato.ai-external', 'location'), ('ashiato.ai-external', 'stay'), ('ashiato.ai-external', 'place'),
        ('ashiato.ai-external', 'app-usage'), ('ashiato.ai-external', 'window'),
        ('ashiato.ai-external', 'browser-history'), ('ashiato.ai-external', 'health'),
        ('ashiato.ai-external', 'operation'),
        ('ashiato.ai-local', 'location'), ('ashiato.ai-local', 'stay'), ('ashiato.ai-local', 'place'),
        ('ashiato.ai-local', 'app-usage'), ('ashiato.ai-local', 'window'),
        ('ashiato.ai-local', 'browser-history'), ('ashiato.ai-local', 'health'),
        ('ashiato.ai-local', 'search-watch'), ('ashiato.ai-local', 'operation'), ('ashiato.ai-local', 'photo'),
        ('ashiato.ai-local', 'video'), ('ashiato.ai-local', 'photo-location'),
        ('ashiato.ai-local', 'screenshot'), ('ashiato.ai-local', 'subjective'), ('ashiato.ai-local', 'attribute')
      ) AS m(identifier, kind)
      JOIN core.satellite s ON s.identifier = m.identifier
      JOIN core.data_kind k ON k.name = m.kind;
    INSERT INTO core.initial_approval_applied (id, applied_at) VALUES (1, now());
  END IF;
END
$initial$;
