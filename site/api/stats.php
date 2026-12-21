<?php
declare(strict_types=1);

ini_set('display_errors', '0');
header('Cache-Control: no-store');
header('Content-Type: application/json; charset=utf-8');
header('X-Content-Type-Options: nosniff');

if (!in_array($_SERVER['REQUEST_METHOD'], ['GET', 'HEAD'], true)) {
    header('Allow: GET, HEAD');
    http_response_code(405);
    exit;
}
if (($_SERVER['QUERY_STRING'] ?? '') !== '') {
    http_response_code(400);
    exit;
}

$dir = getenv('GAUDI2Z_DATA_DIR', true) ?: '/var/lib/gaudi2-z';
$file = $dir . '/reports.sqlite3';
$models = [];
try {
    if (!is_dir($dir) || !is_readable($dir)) {
        throw new RuntimeException();
    }
    if (file_exists($file)) {
        $db = new PDO('sqlite:' . $file, null, null, [
            Pdo\Sqlite::ATTR_OPEN_FLAGS => Pdo\Sqlite::OPEN_READONLY,
            PDO::ATTR_TIMEOUT => 3,
            PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
        ]);
        $db->exec('PRAGMA query_only = ON');
        // Show exact counts for every reported model, however few there are.
        $rows = $db->query(<<<'SQL'
            SELECT model, metric,
                   SUM(CASE WHEN answer='yes' THEN n ELSE 0 END) AS yes_count,
                   SUM(CASE WHEN answer='no'  THEN n ELSE 0 END) AS no_count,
                   SUM(CASE WHEN answer='unknown' THEN n ELSE 0 END) AS unknown_count
              FROM counts
             GROUP BY model, metric
             ORDER BY model, metric
            SQL);
        foreach ($rows as $row) {
            $model = $row['model'];
            $models[$model] ??= ['model' => $model, 'tpc' => null, 'vdec' => null];
            $models[$model][$row['metric']] = ['yes' => (int) $row['yes_count'], 'no' => (int) $row['no_count'],
                'unknown' => (int) $row['unknown_count']];
        }
    }
    echo json_encode(['models' => array_values($models)], JSON_THROW_ON_ERROR);
} catch (Throwable $e) {
    http_response_code(503);
    echo '{"error":"unavailable"}';
}
