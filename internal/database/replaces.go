package database

import (
	"context"
	"slices"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"

	"gorm.io/gorm"
	"gorm.io/gorm/clause"
)

type ReplaceDb struct {
	db *gorm.DB
}

func NewReplaceDb(db *gorm.DB) *ReplaceDb {
	return &ReplaceDb{db: db}
}

func (r ReplaceDb) Add(ctx context.Context, replaces []domain.Replace) error {
	replaces = slices.DeleteFunc(replaces, func(replace domain.Replace) bool {
		return replace.StudentGroupID == 0
	})

	replaceModels := make([]Replace, 0, len(replaces))
	for _, replace := range replaces {
		replaceModels = append(replaceModels, Replace(replace))
	}
	return r.db.WithContext(ctx).
		Clauses(clause.OnConflict{
			Columns: []clause.Column{
				{Name: "student_group_id"},
				{Name: "date"},
				{Name: "lesson_order"},
			},
			DoUpdates: clause.AssignmentColumns([]string{
				"title", "cabinet", "teacher",
			}),
		}).Create(&replaceModels).Error
}
