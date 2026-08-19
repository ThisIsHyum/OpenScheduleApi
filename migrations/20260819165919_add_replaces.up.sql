CREATE TABLE IF NOT EXISTS replaces (
    id BIGINT UNSIGNED PRIMARY KEY AUTO_INCREMENT,

    title VARCHAR(255) NULL,
    cabinet VARCHAR(255) NULL,
    teacher VARCHAR(255) NULL,

    date DATE NOT NULL,
    lesson_order TINYINT UNSIGNED NOT NULL,

    student_group_id INT UNSIGNED NOT NULL,

    UNIQUE(student_group_id, date, lesson_order),
    FOREIGN KEY(student_group_id) REFERENCES student_groups(id) ON DELETE CASCADE
)

