package database

import (
	"context"
	"slices"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"

	"gorm.io/gorm"
	"gorm.io/gorm/clause"
)

type LessonDb struct {
	db *gorm.DB
}

func NewLessonDb(db *gorm.DB) *LessonDb {
	return &LessonDb{db: db}
}

func (l LessonDb) Add(ctx context.Context, lessons []domain.Lesson) error {
	lessons = slices.DeleteFunc(lessons, func(lesson domain.Lesson) bool {
		return lesson.StudentGroupID == 0 || lesson.Title == ""
	})

	lessonModels := make([]Lesson, 0, len(lessons))
	for _, lesson := range lessons {
		lessonModels = append(lessonModels, Lesson(lesson))
	}
	return l.db.WithContext(ctx).
		Clauses(clause.Insert{Modifier: "IGNORE"}).Create(&lessonModels).Error
}
