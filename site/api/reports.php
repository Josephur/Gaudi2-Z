<?php
declare(strict_types=1);

ini_set('display_errors', '0');
umask(0077);
header('Cache-Control: no-store');
header('X-Content-Type-Options: nosniff');

function finish(int $status): never
{
    http_response_code($status);
    exit;
}

// The only state in this file is a coarse global minute bucket and count.
// Hold an exclusive lock across the check and update, including the first POST.
function allowReport(string $path): bool
{
    $file = fopen($path, 'c+');
    if ($file === false) {
        throw new RuntimeException();
    }
    try {
        if (!flock($file, LOCK_EX)) {
            throw new RuntimeException();
        }
        $minute = intdiv(time(), 60);
        $saved = stream_get_contents($file, 64);
        if ($saved === false) {
            throw new RuntimeException();
        }
        $count = 0;
        if (preg_match('/^(\d+) (\d+)$/D', $saved, $m) && (int) $m[1] === $minute) {
            $count = (int) $m[2];
        }
        if ($count >= 60) {
            return false;
        }
        $next = $minute . ' ' . ($count + 1);
        if (!rewind($file) || !ftruncate($file, 0)
            || fwrite($file, $next) !== strlen($next) || !fflush($file)) {
            throw new RuntimeException();
        }
        return true;
    } finally {
        fclose($file);
    }
}

if ($_SERVER['REQUEST_METHOD'] !== 'POST') {
    header('Allow: POST');
    finish(405);
}
if (($_SERVER['QUERY_STRING'] ?? '') !== '') {
    finish(400);
}
if (!preg_match('~^application/json(?:\s*;\s*charset\s*=\s*(?:utf-8|"utf-8"))?$~iD', trim($_SERVER['CONTENT_TYPE'] ?? ''))
    || strcasecmp($_SERVER['HTTP_CONTENT_ENCODING'] ?? 'identity', 'identity') !== 0) {
    finish(415);
}
if ((int) ($_SERVER['CONTENT_LENGTH'] ?? 0) > 512) {
    finish(413);
}
$body = file_get_contents('php://input', false, null, 0, 513);
if ($body === false) {
    finish(400);
}
if (strlen($body) > 512) {
    finish(413);
}

$input = json_decode($body, true, 3);
// The three required keys and their enum values cannot contain colons.
// Each JSON object member needs a literal colon, even with escaped keys.
// This also rejects duplicate members that json_decode would silently merge.
if (!is_array($input) || count($input) !== 3 || substr_count($body, ':') !== 3
    || !in_array($input['model'] ?? null, ['HL-225', 'HL-225B', 'HL-205', 'HL-2080'], true)
    || !in_array($input['tpc_spare_in_use'] ?? null, ['yes', 'no', 'unknown'], true)
    || !in_array($input['decoder_spare_in_use'] ?? null, ['yes', 'no', 'unknown'], true)) {
    finish(400);
}

$dir = getenv('GAUDI2Z_DATA_DIR', true) ?: '/var/lib/gaudi2-z';
try {
    if (!allowReport($dir . '/rate.window')) {
        header('Retry-After: ' . (60 - time() % 60));
        finish(429);
    }

    $db = new PDO('sqlite:' . $dir . '/reports.sqlite3', null, null, [
        PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
        PDO::ATTR_TIMEOUT => 3,
    ]);
    $db->exec('BEGIN IMMEDIATE');
    $db->exec(<<<'SQL'
        CREATE TABLE IF NOT EXISTS counts (
            model TEXT NOT NULL CHECK (model IN ('HL-225','HL-225B','HL-205','HL-2080')),
            metric TEXT NOT NULL CHECK (metric IN ('tpc','vdec')),
            answer TEXT NOT NULL CHECK (answer IN ('yes','no','unknown')),
            n INTEGER NOT NULL CHECK (n > 0),
            PRIMARY KEY (model,metric,answer)
        ) WITHOUT ROWID, STRICT
        SQL);
    $db->exec(<<<'SQL'
        CREATE VIEW IF NOT EXISTS published AS
        SELECT model, metric,
               SUM(CASE WHEN answer='yes' THEN n ELSE 0 END) / 5 * 5 AS yes_count,
               SUM(CASE WHEN answer='no'  THEN n ELSE 0 END) / 5 * 5 AS no_count
          FROM counts
         WHERE answer IN ('yes','no')
         GROUP BY model, metric
        HAVING yes_count >= 5 AND no_count >= 5
        SQL);
    $inc = $db->prepare(<<<'SQL'
        INSERT INTO counts(model, metric, answer, n) VALUES (?, ?, ?, 1)
        ON CONFLICT(model, metric, answer) DO UPDATE SET n = n + 1
        SQL);
    $inc->execute([$input['model'], 'tpc', $input['tpc_spare_in_use']]);
    $inc->execute([$input['model'], 'vdec', $input['decoder_spare_in_use']]);
    $db->exec('COMMIT');
} catch (Throwable $e) {
    // Closing the connection rolls back both increments on any failure.
    unset($inc, $db);
    finish(503);
}
finish(204);
